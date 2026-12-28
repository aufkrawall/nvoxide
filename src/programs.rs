//! The programs that a profile applies to, and the rules of the driver for them.
//!
//! An entry is a file name or a path, and optionally a file that must be in the same
//! folder. `*` in a name stands for any characters. The same program can have several
//! entries with different files.
//!
//! The driver refuses a new entry as "already in use" if an entry of any profile covers it
//! already: `game.exe` covers `C:\Games\game.exe` and `game.exe` with a file, and `g*.exe`
//! covers all of them. For this, it looks only at the part before the `*`. It accepts them
//! in the opposite order, so special entries must be created before general ones.

use std::{cmp::Reverse, collections::HashMap, fmt};

use crate::{
    model::Application,
    nip::{NipFindFile, NipProfile},
    nvapi::{NvApiError, Result},
};

/// The profile database, as far as programs are concerned.
pub trait Database {
    type Profile: Copy;

    fn programs(&mut self, profile: Self::Profile) -> Result<Vec<Application>>;
    /// Returns false if the driver refuses the program as "already in use".
    fn create(&mut self, profile: Self::Profile, program: &Program) -> Result<bool>;
    /// Deletes exactly this entry.
    fn delete(&mut self, profile: Self::Profile, program: &Program) -> Result<()>;
    /// The profile that the driver uses for a file name or path, and its name.
    fn owner(&mut self, program: &str) -> Result<Option<(Self::Profile, String)>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    /// File that must be in the same folder.
    pub find_file: Option<String>,
}

impl Program {
    pub fn new(name: &str, find_file: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            find_file: find_file.filter(|file| !file.is_empty()).map(str::to_owned),
        }
    }

    pub fn of(entry: &Application) -> Self {
        Self::new(&entry.name, Some(&entry.file_in_folder))
    }

    /// Larger for an entry that covers another one.
    fn generality(&self) -> impl Ord + use<> {
        let (start, _) = self.name.split_once('*').unwrap_or((&self.name, ""));
        (
            self.find_file.is_none(),
            self.name.contains('*'),
            Reverse(start.chars().count()),
        )
    }

    /// Whether the driver refuses `other` because of this entry.
    pub fn covers(&self, other: &Self) -> bool {
        let (own, name) = (normalized(&self.name), normalized(&other.name));
        let folders = name.match_indices('/').map(|(index, _)| index + 1);
        let covers = |start: usize| match own.split_once('*') {
            Some((beginning, _)) => name[start..].starts_with(beginning),
            None => name[start..] == own,
        };
        self.find_file.is_none() && folders.chain([0]).any(covers)
    }

    pub fn is(&self, other: &Application) -> bool {
        same(&self.name, &other.name)
            && same(
                self.find_file.as_deref().unwrap_or_default(),
                &other.file_in_folder,
            )
    }
}

/// A program that was not added, because it belongs to another profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub program: String,
    pub owner: Option<String>,
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let program = &self.program;
        match &self.owner {
            Some(owner) => write!(f, "{program} already belongs to the profile \"{owner}\""),
            None => write!(f, "{program} already belongs to another profile"),
        }
    }
}

/// The driver stores paths in lower case and with `/`.
fn normalized(text: &str) -> String {
    text.to_lowercase().replace('\\', "/")
}

fn same(a: &str, b: &str) -> bool {
    a == b || normalized(a) == normalized(b)
}

fn same_file(a: &Option<String>, b: &Option<String>) -> bool {
    same(
        a.as_deref().unwrap_or_default(),
        b.as_deref().unwrap_or_default(),
    )
}

pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Adds a program to a profile. More general entries that cover it, also those of other
/// profiles, are taken out for a moment and put back. The original does this for paths.
pub fn add<D: Database>(database: &mut D, profile: D::Profile, program: &Program) -> Result<()> {
    add_in_transaction(database, profile, program, false)
}

fn add_in_transaction<D: Database>(
    database: &mut D,
    profile: D::Profile,
    program: &Program,
    rollback_on_predefined_loss: bool,
) -> Result<()> {
    if database.create(profile, program)? {
        return Ok(());
    }
    let own = database.programs(profile)?;
    if own.iter().any(|entry| program.is(entry)) {
        return Ok(());
    }
    let mut taken: Vec<(D::Profile, Program)> = Vec::new();
    let mut took_predefined = false;
    let mut last_owner = None;
    let added = loop {
        let owner = match database.owner(&program.name)? {
            None => database.owner(file_name(&program.name))?,
            owner => owner,
        };
        let Some((owner, name)) = owner else {
            break false;
        };
        last_owner = Some(name);
        let entries = database.programs(owner)?;
        // Taking a covering entry cannot free an exact duplicate. In particular,
        // restoring a deleted predefined entry as a user entry would change its owner.
        if entries.iter().any(|entry| program.is(entry)) {
            break false;
        }
        let covering = entries.iter().find_map(|entry| {
            let other = Program::of(entry);
            // Never take a program away from another profile, nor anything that `create`
            // could not put back.
            let movable = other.generality() > program.generality()
                && entry.launcher.is_empty()
                && entry.command_line.is_empty();
            (movable && other.covers(program)).then_some((other, entry.predefined))
        });
        let Some((covering, predefined)) = covering else {
            break false;
        };
        database.delete(owner, &covering)?;
        took_predefined |= predefined;
        taken.push((owner, covering));
        if database.create(profile, program)? {
            break true;
        }
    };
    if !added && took_predefined && rollback_on_predefined_loss {
        return Err(NvApiError::InvalidValue(format!(
            "import canceled while adding {}: a predefined program could not be restored exactly",
            program.name
        )));
    }
    taken.sort_by_key(|(_, program)| program.generality());
    for (owner, program) in taken {
        if !database.create(owner, &program)? {
            return Err(NvApiError::InvalidValue(format!(
                "{} could not be put back into its profile",
                program.name
            )));
        }
    }
    if added {
        Ok(())
    } else {
        Err(NvApiError::ProgramInUse(Conflict {
            program: program.name.clone(),
            owner: last_owner,
        }))
    }
}

pub enum Replacement {
    Apply,
    Preserve(Vec<Conflict>),
}

struct PendingReplacement<P> {
    profile: P,
    requests: Vec<(Program, bool)>,
    removals: Vec<Program>,
    conflicts: Vec<Conflict>,
}

/// Release unlisted entries before the ordinary import, so an application can move in
/// either file order. For an existing profile with a nonempty application list, first
/// confirm that at least one of its requested entries will survive the replacement.
pub fn prepare_replace<D: Database>(
    database: &mut D,
    targets: &[(Option<D::Profile>, &NipProfile)],
) -> Result<Vec<Replacement>> {
    let mut pending = Vec::new();
    for (index, &(handle, file)) in targets.iter().enumerate() {
        let Some(profile) = handle else {
            continue;
        };
        let requests = programs_of(file);
        let mut retained = false;
        let mut removals = Vec::new();
        for entry in database.programs(profile)? {
            if requests
                .iter()
                .any(|request| matches_entry(request, &entry))
            {
                retained = true;
            } else if !entry.name.is_empty() || !file.executables.items.iter().any(String::is_empty)
            {
                removals.push(Program::of(&entry));
            }
        }
        if requests.is_empty() || retained {
            for program in removals {
                database.delete(profile, &program)?;
            }
        } else if !removals.is_empty() {
            pending.push((
                index,
                PendingReplacement {
                    profile,
                    requests,
                    removals,
                    conflicts: Vec::new(),
                },
            ));
        }
    }

    while !pending.is_empty() {
        let count = pending.len();
        let mut blocked = Vec::new();
        for (index, mut replacement) in pending {
            replacement.conflicts.clear();
            for (program, _) in &replacement.requests {
                match add_in_transaction(database, replacement.profile, program, true) {
                    Ok(()) => break,
                    Err(NvApiError::ProgramInUse(conflict)) => replacement.conflicts.push(conflict),
                    Err(error) => return Err(error),
                }
            }
            if replacement.conflicts.len() == replacement.requests.len() {
                blocked.push((index, replacement));
            } else {
                for program in &replacement.removals {
                    database.delete(replacement.profile, program)?;
                }
            }
        }
        pending = blocked;
        if pending.len() < count {
            continue;
        }
        // A standstill may still contain an exact cycle, such as a two-profile swap.
        // Each participant will get a different entry once all of them release theirs.
        let cycle = exact_move_cycle(&pending);
        if cycle.is_empty() {
            break;
        }
        for &(index, _) in &cycle {
            let replacement = &mut pending[index].1;
            for program in replacement.removals.drain(..) {
                database.delete(replacement.profile, &program)?;
            }
        }
        for (index, request) in cycle {
            let replacement = &pending[index].1;
            add_in_transaction(
                database,
                replacement.profile,
                &replacement.requests[request].0,
                true,
            )?;
        }
        pending.retain(|(_, replacement)| !replacement.removals.is_empty());
    }

    let mut results: Vec<_> = (0..targets.len()).map(|_| Replacement::Apply).collect();
    for (index, replacement) in pending {
        if !replacement.conflicts.is_empty() {
            results[index] = Replacement::Preserve(replacement.conflicts);
        }
    }
    Ok(results)
}

fn exact_move_cycle<P>(pending: &[(usize, PendingReplacement<P>)]) -> Vec<(usize, usize)> {
    let key = |program: &Program| {
        (
            normalized(&program.name),
            normalized(program.find_file.as_deref().unwrap_or_default()),
        )
    };
    let mut owners = HashMap::new();
    for (index, (_, replacement)) in pending.iter().enumerate() {
        for program in &replacement.removals {
            owners.insert(key(program), index);
        }
    }
    let mut edges = vec![Vec::new(); pending.len()];
    let mut dependents = vec![Vec::new(); pending.len()];
    for (index, (_, replacement)) in pending.iter().enumerate() {
        for (request, (program, _)) in replacement.requests.iter().enumerate() {
            if let Some(&owner) = owners.get(&key(program)).filter(|&&owner| owner != index) {
                edges[index].push((owner, request));
                dependents[owner].push(index);
            }
        }
    }

    // Drop profiles with no pending source for any request, and their blocked dependents.
    let mut remaining: Vec<_> = edges.iter().map(Vec::len).collect();
    let mut dead: Vec<_> = (0..pending.len())
        .filter(|&index| remaining[index] == 0)
        .collect();
    while let Some(index) = dead.pop() {
        for &dependent in &dependents[index] {
            remaining[dependent] -= 1;
            if remaining[dependent] == 0 {
                dead.push(dependent);
            }
        }
    }
    let Some(mut index) = remaining.iter().position(|&count| count > 0) else {
        return Vec::new();
    };
    let mut path = Vec::new();
    let mut visited = vec![None; pending.len()];
    loop {
        if let Some(start) = visited[index] {
            return path.split_off(start);
        }
        visited[index] = Some(path.len());
        let &(owner, request) = edges[index]
            .iter()
            .find(|&&(owner, _)| remaining[owner] > 0)
            .expect("remaining edge to another profile");
        path.push((index, request));
        index = owner;
    }
}

/// Adds the programs of a `.nip` file.
pub fn import<D: Database>(
    database: &mut D,
    profile: D::Profile,
    file: &NipProfile,
) -> Result<(Vec<Conflict>, bool)> {
    let existing = database.programs(profile)?;
    let requests = programs_of(file);
    let mut conflicts = Vec::new();
    for request in &requests {
        if existing.iter().any(|entry| matches_entry(request, entry)) {
            continue;
        }
        match add_in_transaction(database, profile, &request.0, true) {
            Ok(()) => {}
            Err(NvApiError::ProgramInUse(conflict)) => conflicts.push(conflict),
            Err(error) => return Err(error),
        }
    }
    let all_conflicted = !requests.is_empty() && conflicts.len() == requests.len();
    Ok((conflicts, all_conflicted))
}

fn matches_entry((program, only_new_names): &(Program, bool), entry: &Application) -> bool {
    program.is(entry) || (*only_new_names && same(&program.name, &entry.name))
}

/// Builds the union of the entries explicitly listed across files. The legacy fallback for
/// bare names applies when comparing a file to existing driver entries.
pub fn merge(target: &mut NipProfile, source: &NipProfile) {
    let mut programs: Vec<Program> = Vec::new();
    for (program, _) in programs_of(target).into_iter().chain(programs_of(source)) {
        let exists = programs.iter().any(|other| {
            same(&program.name, &other.name) && same_file(&program.find_file, &other.find_file)
        });
        if !exists {
            programs.push(program);
        }
    }
    let names = target.executables.items.iter();
    let nameless = names
        .chain(&source.executables.items)
        .any(String::is_empty)
        .then(String::new);
    target.executables.items = programs
        .iter()
        .map(|program| program.name.clone())
        .chain(nameless)
        .collect();
    target.executable_find_files.items = programs
        .into_iter()
        .filter_map(|program| {
            Some(NipFindFile {
                executable: program.name,
                find_file: program.find_file?,
            })
        })
        .collect();
}

/// The programs of a file in the order that the driver needs. A name is listed once for each
/// of its entries, and separately the files that belong to it, so the entries without a file
/// are those that are left over.
///
/// The second value says that the file knows nothing about files in the same folder, like
/// those of older versions of the original. Such a program is only added if the profile has
/// no entry with its name.
fn programs_of(file: &NipProfile) -> Vec<(Program, bool)> {
    let mut programs: Vec<(Program, bool)> = Vec::new();
    let names = &file.executables.items;
    for (index, name) in names.iter().enumerate() {
        // The driver itself has entries without a name, but does not accept them.
        if name.is_empty() || names[..index].iter().any(|other| same(name, other)) {
            continue;
        }
        let count = names.iter().filter(|other| same(name, other)).count();
        let mut files: Vec<&str> = Vec::new();
        for item in &file.executable_find_files.items {
            let new = !files.iter().any(|other| same(other, &item.find_file));
            if same(name, &item.executable) && !item.find_file.is_empty() && new {
                files.push(&item.find_file);
            }
        }
        programs.extend(
            files
                .iter()
                .map(|file| (Program::new(name, Some(file)), false)),
        );
        if count > files.len() {
            programs.push((Program::new(name, None), files.is_empty()));
        }
    }
    programs.sort_by_key(|(program, _)| program.generality());
    programs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        driver::{Backend, open_backend},
        nip::{NipImportMode, NipProfiles},
    };

    fn file(name: &str, programs: &[(&str, &str)]) -> NipProfile {
        let mut file = NipProfile {
            profile_name: name.into(),
            ..NipProfile::default()
        };
        for (executable, find_file) in programs {
            file.executables.items.push((*executable).into());
            if !find_file.is_empty() {
                file.executable_find_files.items.push(NipFindFile {
                    executable: (*executable).into(),
                    find_file: (*find_file).into(),
                });
            }
        }
        file
    }

    fn entries(backend: &mut dyn Backend, profile: &str) -> Vec<(String, String)> {
        let profile = backend.profile(profile, &[]).expect("profile");
        let mut entries: Vec<_> = profile
            .applications
            .into_iter()
            .map(|entry| (entry.name, entry.file_in_folder))
            .collect();
        entries.sort();
        entries
    }

    fn import(
        backend: &mut dyn Backend,
        files: Vec<NipProfile>,
        mode: NipImportMode,
    ) -> Vec<String> {
        let count = files.len();
        let report = backend.import_nip(&NipProfiles { profiles: files }, mode);
        let report = report.expect("import");
        let imported = count - report.refused_profiles;
        assert_eq!(
            report.summary(count),
            format!("Imported {imported} profile(s)")
        );
        report.conflicts
    }

    /// Regression: only the first file was used for all entries with the same name, and the
    /// driver refused the second one, which ended the whole import.
    #[test]
    fn several_entries_for_one_program_are_imported() {
        let mut backend = open_backend(true).expect("mock");
        let programs = [
            ("game.exe", ""),
            ("game.exe", "a.dll"),
            ("game.exe", "b.dll"),
            ("bin/game.exe", ""),
        ];
        for mode in [NipImportMode::Replace, NipImportMode::Merge] {
            let conflicts = import(&mut *backend, vec![file("New", &programs)], mode);
            assert_eq!(conflicts, Vec::<String>::new());
            let mut wanted = programs.map(|(name, find)| (name.to_owned(), find.to_owned()));
            wanted.sort();
            assert_eq!(entries(&mut *backend, "New"), wanted);
        }
    }

    /// Regression: one program in another profile ended the import of all profiles.
    #[test]
    fn a_conflict_costs_only_the_program_and_is_reported() {
        let mut backend = open_backend(true).expect("mock");
        let before = entries(&mut *backend, "Red Dead Redemption 2");
        let conflicts = import(
            &mut *backend,
            vec![
                file("Taken", &[("reddeadredemption2.exe", "")]),
                file(
                    "Partly",
                    &[("reddeadredemption2.exe", ""), ("free.exe", "")],
                ),
                file("Free", &[("other.exe", "")]),
            ],
            NipImportMode::Replace,
        );
        assert_eq!(conflicts.len(), 2, "{conflicts:?}");
        assert!(conflicts[0].starts_with("Taken was not imported: "));
        assert!(conflicts[1].starts_with("Partly: "));
        assert!(
            conflicts
                .iter()
                .all(|text| text.contains("\"Red Dead Redemption 2\"")),
            "{conflicts:?}"
        );
        assert!(
            backend.profile("Taken", &[]).is_err(),
            "a new profile without any program would have no effect"
        );
        assert_eq!(
            entries(&mut *backend, "Partly"),
            [("free.exe".into(), String::new())]
        );
        assert_eq!(
            entries(&mut *backend, "Free"),
            [("other.exe".into(), String::new())]
        );
        assert_eq!(entries(&mut *backend, "Red Dead Redemption 2"), before);
    }

    #[test]
    fn a_general_entry_is_not_taken_from_another_profile() {
        let mut backend = open_backend(true).expect("mock");
        backend.create_profile("New").expect("create");
        let before = entries(&mut *backend, "Red Dead Redemption 2");
        let error = backend
            .add_application("New", "RedDeadRedemption2.exe", None)
            .expect_err("in use");
        assert!(
            error.to_string().contains("\"Red Dead Redemption 2\""),
            "{error}"
        );
        assert_eq!(entries(&mut *backend, "Red Dead Redemption 2"), before);
        assert!(entries(&mut *backend, "New").is_empty());

        for (name, find_file) in [
            (r"D:\Games\reddeadredemption2.exe", None),
            ("reddeadredemption2.exe", Some("x.dll")),
        ] {
            backend
                .add_application("New", name, find_file)
                .expect("added");
            assert_eq!(entries(&mut *backend, "Red Dead Redemption 2"), before);
        }
        assert_eq!(entries(&mut *backend, "New").len(), 2);
    }

    #[test]
    fn files_of_older_versions_leave_existing_entries_alone() {
        let mut backend = open_backend(true).expect("mock");
        let new = [("game.exe", "a.dll"), ("c:/x/tool.exe", "")];
        import(
            &mut *backend,
            vec![file("New", &new)],
            NipImportMode::Replace,
        );
        let before = entries(&mut *backend, "New");
        let old = [("Game.exe", ""), (r"C:\x\tool.exe", "")];
        let conflicts = import(
            &mut *backend,
            vec![file("New", &old)],
            NipImportMode::Replace,
        );
        assert_eq!(conflicts, Vec::<String>::new());
        assert_eq!(entries(&mut *backend, "New"), before);
    }

    /// Regression: if the new owner came first in the file, the program was refused there and
    /// then removed from the old one.
    #[test]
    fn a_program_can_move_to_another_profile_in_any_order() {
        for receiver_first in [true, false] {
            let mut backend = open_backend(true).expect("mock");
            let before = vec![file("Old", &[("game.exe", ""), ("tool.exe", "")])];
            import(&mut *backend, before, NipImportMode::Replace);
            let mut files = vec![
                file("New", &[("game.exe", "")]),
                file("Old", &[("tool.exe", "")]),
            ];
            if !receiver_first {
                files.reverse();
            }
            let conflicts = import(&mut *backend, files, NipImportMode::Replace);
            assert_eq!(conflicts, Vec::<String>::new());
            let entry = |name: &str| [(name.to_owned(), String::new())];
            assert_eq!(entries(&mut *backend, "New"), entry("game.exe"));
            assert_eq!(entries(&mut *backend, "Old"), entry("tool.exe"));
        }
    }

    #[test]
    fn a_refused_replace_keeps_apps_and_settings_through_a_chain_of_moves() {
        for owner_first in [true, false] {
            let mut backend = open_backend(true).expect("mock");
            let mut owner = file("Owner", &[("owner.exe", "")]);
            owner.settings.items.push(crate::nip::NipSetting {
                setting_id: 0x1080_8001,
                setting_value: "45".into(),
                ..Default::default()
            });
            let mut dependent = file("Dependent", &[("dependent.exe", "")]);
            dependent.settings.items = owner.settings.items.clone();
            import(
                &mut *backend,
                vec![owner, dependent],
                NipImportMode::Replace,
            );
            let mut replacements = vec![
                file("Owner", &[("reddeadredemption2.exe", "")]),
                file("Dependent", &[("owner.exe", "")]),
                file("Third", &[("dependent.exe", "")]),
                file("Free", &[("free.exe", "")]),
            ];
            if !owner_first {
                replacements.reverse();
            }
            let count = replacements.len();
            let report = backend
                .import_nip(
                    &NipProfiles {
                        profiles: replacements,
                    },
                    NipImportMode::Replace,
                )
                .expect("replace");
            assert_eq!(report.refused_profiles, 3, "{report:?}");
            assert_eq!(report.summary(count), "Imported 1 profile(s)");
            assert_eq!(report.conflicts.len(), 3);
            for (name, executable) in [
                ("Owner", "owner.exe"),
                ("Dependent", "dependent.exe"),
                ("Free", "free.exe"),
            ] {
                assert_eq!(
                    entries(&mut *backend, name),
                    [(executable.into(), "".into())]
                );
                if name != "Free" {
                    let profile = backend.profile(name, &[]).expect("retained profile");
                    assert_eq!(
                        profile.settings[&0x1080_8001].current_value,
                        crate::model::SettingValue::Dword(45)
                    );
                }
            }
            assert!(backend.profile("Third", &[]).is_err());
        }
    }

    #[test]
    fn a_partial_replace_and_an_empty_replace_apply_to_existing_profiles() {
        let mut backend = open_backend(true).expect("mock");
        import(
            &mut *backend,
            vec![
                file("Existing", &[("old.exe", "")]),
                file("Empty", &[("clear.exe", "")]),
            ],
            NipImportMode::Replace,
        );
        let conflicts = import(
            &mut *backend,
            vec![
                file(
                    "Existing",
                    &[("reddeadredemption2.exe", ""), ("free.exe", "")],
                ),
                file("Empty", &[]),
            ],
            NipImportMode::Replace,
        );
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts[0].starts_with("Existing: "));
        assert_eq!(
            entries(&mut *backend, "Existing"),
            [("free.exe".into(), "".into())]
        );
        assert!(entries(&mut *backend, "Empty").is_empty());
    }

    #[test]
    fn swapping_two_programs_keeps_the_cycle_intact_when_a_third_profile_wants_one() {
        let mut backend = open_backend(true).expect("mock");
        import(
            &mut *backend,
            vec![
                file("First", &[("a.exe", "")]),
                file("Second", &[("b.exe", "")]),
                file("Third", &[("c.exe", "")]),
            ],
            NipImportMode::Replace,
        );
        let conflicts = import(
            &mut *backend,
            vec![
                file("First", &[("b.exe", "")]),
                file("Second", &[("c.exe", "")]),
                file("Third", &[("b.exe", "")]),
            ],
            NipImportMode::Replace,
        );
        assert_eq!(conflicts.len(), 1);
        assert!(conflicts[0].starts_with("First was not imported: "));
        for (profile, executable) in [("First", "a.exe"), ("Second", "c.exe"), ("Third", "b.exe")] {
            assert_eq!(
                entries(&mut *backend, profile),
                [(executable.into(), "".into())]
            );
        }
    }

    /// Regression: entries with a name from the file stayed, whatever their file was.
    #[test]
    fn replacing_removes_entries_with_other_files() {
        let mut backend = open_backend(true).expect("mock");
        let old = [("game.exe", ""), ("game.exe", "a.dll")];
        let new = [("Game.exe", "b.dll")];
        for (programs, mode, count) in [
            (&old[..], NipImportMode::Replace, 2),
            (&new[..], NipImportMode::Merge, 3),
            (&new[..], NipImportMode::Replace, 1),
        ] {
            import(&mut *backend, vec![file("New", programs)], mode);
            assert_eq!(entries(&mut *backend, "New").len(), count, "{mode:?}");
        }
        assert_eq!(entries(&mut *backend, "New")[0].1, "b.dll");
    }

    /// Regression: the last file won, so the other conditions were lost.
    #[test]
    fn merged_files_keep_all_entries_of_a_program() {
        let mut merged = file("New", &[("game.exe", "a.dll"), ("old.exe", "")]);
        for programs in [
            [("Game.exe", "b.dll"), ("", "")],
            // Listed twice, so one entry has no file.
            [("game.exe", "b.dll"), ("game.exe", "")],
            // Like an older version writes it, which adds only new names.
            [("game.exe", ""), ("old.exe", "")],
        ] {
            merge(&mut merged, &file("New", &programs));
        }
        assert_eq!(merged.executables.items.len(), 5, "{merged:?}");
        let mut backend = open_backend(true).expect("mock");
        import(&mut *backend, vec![merged], NipImportMode::Replace);
        let wanted = [
            ("game.exe", ""),
            ("game.exe", "a.dll"),
            ("game.exe", "b.dll"),
            ("old.exe", ""),
        ];
        assert_eq!(
            entries(&mut *backend, "New"),
            wanted.map(|(name, find)| (name.to_owned(), find.to_owned()))
        );
    }

    #[test]
    fn merging_plain_and_conditional_entries_keeps_both_in_either_order() {
        let plain = file("New", &[("game.exe", "")]);
        let conditional = file("New", &[("game.exe", "a.dll")]);
        for (mut target, source) in [(plain.clone(), &conditional), (conditional.clone(), &plain)] {
            merge(&mut target, source);
            let mut backend = open_backend(true).expect("mock");
            let conflicts = import(&mut *backend, vec![target], NipImportMode::Replace);
            assert!(conflicts.is_empty(), "{conflicts:?}");
            assert_eq!(
                entries(&mut *backend, "New"),
                [
                    ("game.exe".into(), "".into()),
                    ("game.exe".into(), "a.dll".into())
                ]
            );
        }
    }

    #[test]
    fn wildcards_do_not_block_special_names() {
        let mut backend = open_backend(true).expect("mock");
        let programs = [
            ("tool*.exe", ""),
            ("tool-2.10.exe", ""),
            ("tool-2*.exe", ""),
        ];
        let conflicts = import(
            &mut *backend,
            vec![
                file("Wide", &programs),
                file("Narrow", &[("Tool-3.exe", ""), ("bin/tool.exe", "")]),
                file("Path", &[(r"C:\x\bin\tool.exe", "")]),
            ],
            NipImportMode::Replace,
        );
        assert_eq!(conflicts, Vec::<String>::new());
        assert_eq!(entries(&mut *backend, "Wide").len(), 3);
        assert_eq!(entries(&mut *backend, "Narrow").len(), 2);
        assert_eq!(entries(&mut *backend, "Path").len(), 1);
        // The name is taken now, also for a profile with a wildcard.
        let error = backend.add_application("Wide", "tool-3.exe", None);
        assert!(
            error
                .expect_err("in use")
                .to_string()
                .contains("\"Narrow\"")
        );
        assert_eq!(entries(&mut *backend, "Wide").len(), 3);
    }

    /// Regression: the call for this knew only the name and did not find such entries.
    #[test]
    fn an_entry_with_a_file_can_be_removed() {
        let mut backend = open_backend(true).expect("mock");
        let programs = [
            ("game.exe", ""),
            ("game.exe", "a.dll"),
            ("game.exe", "b.dll"),
        ];
        import(
            &mut *backend,
            vec![file("New", &programs)],
            NipImportMode::Replace,
        );
        let wanted = Program::new("game.exe", Some("b.dll"));
        backend.delete_application("New", &wanted).expect("removed");
        assert_eq!(
            entries(&mut *backend, "New"),
            [
                ("game.exe".into(), String::new()),
                ("game.exe".into(), "a.dll".into())
            ]
        );
        assert!(backend.delete_application("New", &wanted).is_err());
    }
}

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

use std::{cmp::Reverse, fmt};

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
    if database.create(profile, program)? {
        return Ok(());
    }
    let own = database.programs(profile)?;
    if own.iter().any(|entry| program.is(entry)) {
        return Ok(());
    }
    let mut taken: Vec<(D::Profile, Program)> = Vec::new();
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
        let covering = entries.iter().find_map(|entry| {
            let other = Program::of(entry);
            // Never take a program away from another profile, nor anything that `create`
            // could not put back.
            let movable = other.generality() > program.generality()
                && entry.launcher.is_empty()
                && entry.command_line.is_empty();
            (movable && other.covers(program)).then_some(other)
        });
        let Some(covering) = covering else {
            break false;
        };
        database.delete(owner, &covering)?;
        taken.push((owner, covering));
        if database.create(profile, program)? {
            break true;
        }
    };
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

/// Removes the programs from a profile that a `.nip` file does not list for it. Do this for all
/// profiles of an import before adding programs to any of them: a program that moves from one
/// profile to another must be free by then.
pub fn remove_unlisted<D: Database>(
    database: &mut D,
    profile: D::Profile,
    file: &NipProfile,
) -> Result<()> {
    let listed = programs_of(file);
    for entry in database.programs(profile)? {
        let keep = if entry.name.is_empty() {
            // The driver itself has such entries, but could not create them again.
            file.executables.items.iter().any(String::is_empty)
        } else {
            listed.iter().any(|(program, only_new_names)| {
                program.is(&entry) || (*only_new_names && same(&program.name, &entry.name))
            })
        };
        if !keep {
            database.delete(profile, &Program::of(&entry))?;
        }
    }
    Ok(())
}

/// Adds the programs of a `.nip` file.
pub fn import<D: Database>(
    database: &mut D,
    profile: D::Profile,
    file: &NipProfile,
) -> Result<Vec<Conflict>> {
    let existing = database.programs(profile)?;
    let mut conflicts = Vec::new();
    for (program, only_new_names) in programs_of(file) {
        let exists = existing
            .iter()
            .any(|entry| program.is(entry) || (only_new_names && same(&program.name, &entry.name)));
        if exists {
            continue;
        }
        match add(database, profile, &program) {
            Ok(()) => {}
            Err(NvApiError::ProgramInUse(conflict)) => conflicts.push(conflict),
            Err(error) => return Err(error),
        }
    }
    Ok(conflicts)
}

/// Adds the programs of `source` to `target`, with the same result as importing one file after
/// the other.
pub fn merge(target: &mut NipProfile, source: &NipProfile) {
    let mut programs: Vec<Program> = Vec::new();
    for (program, only_new_names) in programs_of(target).into_iter().chain(programs_of(source)) {
        let exists = programs.iter().any(|other| {
            same(&program.name, &other.name)
                && (only_new_names || same_file(&program.find_file, &other.find_file))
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

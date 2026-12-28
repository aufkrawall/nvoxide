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
    nip::NipProfile,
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

/// Adds the programs of a `.nip` file; with `replace`, others are removed from the profile.
/// Entries of the profile whose name is in the file stay as they are.
pub fn import<D: Database>(
    database: &mut D,
    profile: D::Profile,
    file: &NipProfile,
    replace: bool,
) -> Result<Vec<Conflict>> {
    let mut existing = database.programs(profile)?;
    if replace {
        let mut removed = Vec::new();
        existing.retain(|entry| {
            let keep = file
                .executables
                .items
                .iter()
                .any(|name| same(name, &entry.name));
            if !keep {
                removed.push(Program::of(entry));
            }
            keep
        });
        for program in removed {
            database.delete(profile, &program)?;
        }
    }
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
        nip::{NipFindFile, NipImportMode, NipProfiles},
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

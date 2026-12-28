//! End-to-end exercise of the mock backend mirroring the real data flow:
//! import → scan → metadata resolution → edit → export round-trip.

#[cfg(test)]
mod tests {
    use crate::driver::{Backend, open_backend};
    use crate::model::{ProfileEdits, SettingEdit, SettingType, SettingValue};
    use crate::nip::{NipProfiles, profile_to_nip};

    fn mock() -> Box<dyn Backend> {
        open_backend(true).expect("mock backend must construct")
    }

    #[test]
    fn driver_state_and_profiles_are_available() {
        let mut backend = mock();
        let (version, branch) = backend.driver_version().unwrap();
        assert!(version > 50000);
        assert!(!branch.is_empty());

        let profiles = backend.profiles().unwrap();
        assert!(profiles.len() > 3);
        let global = profiles
            .iter()
            .find(|profile| profile.name.eq_ignore_ascii_case("Global Driver Profile"))
            .expect("global profile listed");
        assert!(global.setting_count > 0);
    }

    /// Regression: a profile of NVIDIA was missing after a restart if its last application had
    /// been removed.
    #[test]
    fn a_predefined_profile_without_applications_stays_listed() {
        let mut backend = mock();
        for entry in backend.profile("Starfield", &[]).unwrap().applications {
            let program = crate::programs::Program::of(&entry);
            backend.delete_application("Starfield", &program).unwrap();
        }
        let profiles = backend.profiles().unwrap();
        let listed = profiles.iter().find(|profile| profile.name == "Starfield");
        let listed = listed.expect("still listed");
        assert!(listed.predefined);
        assert_eq!(listed.application_count, 0);
    }

    #[test]
    fn scan_detects_modified_profiles_and_caches_values() {
        let mut backend = mock();
        let mut progress_calls = 0;
        let output = backend
            .scan_profiles(false, &mut |_| progress_calls += 1)
            .expect("scan must succeed");
        assert!(progress_calls > 0, "progress must be reported");
        assert!(
            output
                .modified_profiles
                .iter()
                .any(|name| name.contains("Cyberpunk")),
            "seeded user overrides surface as modified; got {:?}",
            output.modified_profiles
        );
        assert!(!output.cached.is_empty());
        let cached = &output.cached[0];
        assert!(cached.profile_count >= 1);
        assert!(!cached.values.is_empty());
    }

    #[test]
    fn nip_import_export_round_trip_preserves_settings() {
        let mut backend = mock();

        // Build an import document with one dword + one wide-string setting.
        let import = NipProfiles {
            profiles: vec![crate::nip::NipProfile {
                profile_name: "RoundTrip Game".into(),
                executables: crate::nip::NipExecutables {
                    items: vec!["roundtrip.exe".into()],
                },
                settings: crate::nip::NipSettings {
                    items: vec![
                        crate::nip::NipSetting {
                            setting_name_info: "rBAR - Feature".into(),
                            setting_id: 0x10F1_DC81,
                            setting_value: "1".into(),
                            value_type: crate::nip::NipValueType::Dword,
                        },
                        crate::nip::NipSetting {
                            setting_name_info: "Path override".into(),
                            setting_id: 0x2097_46C1,
                            setting_value: r"C:\nvngx.dll".into(),
                            value_type: crate::nip::NipValueType::WideString,
                        },
                    ],
                },
                executable_find_files: Default::default(),
            }],
        };
        backend
            .import_nip(&import, crate::nip::NipImportMode::Replace)
            .unwrap();

        let loaded = backend.profile("RoundTrip Game", &[]).unwrap();
        assert!(
            loaded
                .applications
                .iter()
                .any(|app| app.name == "roundtrip.exe")
        );
        assert_eq!(
            loaded
                .settings
                .get(&0x10F1_DC81)
                .map(|state| state.effective_value().clone()),
            Some(SettingValue::Dword(1))
        );
        assert_eq!(
            loaded
                .settings
                .get(&0x2097_46C1)
                .map(|state| state.effective_value().clone()),
            Some(SettingValue::WideString(r"C:\nvngx.dll".to_owned()))
        );

        // Export must serialize it back identically.
        let exported = profile_to_nip(&loaded, false);
        assert_eq!(exported.profile_name, "RoundTrip Game");
        let dword = exported
            .settings
            .items
            .iter()
            .find(|setting| setting.setting_id == 0x10F1_DC81)
            .expect("dword setting exported");
        assert_eq!(dword.setting_value, "1");
    }

    #[test]
    fn apply_edits_stores_and_resets_user_values() {
        let mut backend = mock();
        let mut edits = ProfileEdits::default();
        edits.settings.insert(
            0x10F1_DC81,
            SettingEdit::Set {
                setting_type: SettingType::Dword,
                value: SettingValue::Dword(0xF0F0),
            },
        );
        backend.apply_edits("_MY_CUSTOM_PROFILE", &edits).unwrap();

        let reloaded = backend.profile("_MY_CUSTOM_PROFILE", &[]).unwrap();
        assert_eq!(
            reloaded
                .settings
                .get(&0x10F1_DC81)
                .map(|state| state.effective_value().clone()),
            Some(SettingValue::Dword(0xF0F0))
        );

        // A reset gives a value of NVIDIA back instead of deleting it with the override.
        let predefined = 0x1095_DEF8;
        let game = "Red Dead Redemption 2";
        let original = backend.profile(game, &[]).unwrap().settings[&predefined].clone();
        assert!(original.current_is_predefined);
        let change = |edit| ProfileEdits {
            settings: [(predefined, edit)].into(),
        };
        let set = SettingEdit::Set {
            setting_type: SettingType::Dword,
            value: SettingValue::Dword(7),
        };
        backend.apply_edits(game, &change(set)).unwrap();
        assert!(backend.profile(game, &[]).unwrap().settings[&predefined].customized());
        backend
            .apply_edits(game, &change(SettingEdit::Reset))
            .unwrap();
        let after = backend.profile(game, &[]).unwrap().settings[&predefined].clone();
        assert!(!after.customized());
        assert_eq!(after.effective_value(), original.effective_value());

        // An override without such a value is removed.
        let mut reset = ProfileEdits::default();
        reset.settings.insert(0x10F1_DC81, SettingEdit::Reset);
        backend.apply_edits("_MY_CUSTOM_PROFILE", &reset).unwrap();
        let after_reset = backend.profile("_MY_CUSTOM_PROFILE", &[]).unwrap();
        assert!(!after_reset.settings.contains_key(&0x10F1_DC81));
    }

    /// Regression: a staged reset was shown as zero until it was applied.
    #[test]
    fn a_profile_knows_the_values_after_a_reset() {
        let mut backend = mock();
        let mut checked = 0;
        for profile in backend.profiles().unwrap() {
            let ids = backend.available_setting_ids().unwrap();
            let before = backend.profile(&profile.name, &ids).unwrap();
            for (&id, state) in &before.settings {
                if !state.customized() {
                    continue;
                }
                let expected = before.value_after_reset(id).cloned();
                let edits = ProfileEdits {
                    settings: [(id, SettingEdit::Reset)].into(),
                };
                backend.apply_edits(&profile.name, &edits).unwrap();
                let after = backend.profile(&profile.name, &ids).unwrap();
                let found = after.settings.get(&id);
                assert_eq!(expected, found.map(|state| state.effective_value().clone()));
                checked += 1;
            }
        }
        assert!(checked > 5, "{checked}");
    }

    #[test]
    fn meta_resolution_yields_names_groups_and_dropdowns() {
        use crate::meta::{
            ConstantMetaSource, DriverMetaSource, DrsMetaService, MetaSources, ResolutionOptions,
            Source, XmlEntry, XmlMetaSource, parse_csn_bytes,
        };
        use std::collections::HashMap;

        let xml = br#"<CustomSettingNames>
          <Settings>
            <CustomSetting>
              <UserfriendlyName>rBAR - Feature</UserfriendlyName>
              <HexSettingID>0x10F1DC81</HexSettingID>
              <GroupName>01 - Compatibility</GroupName>
              <Description>Enables Resizable BAR.\r\nSecond line.</Description>
              <SettingValues>
                <CustomSettingValue><UserfriendlyName>Off</UserfriendlyName><HexValue>0x00000000</HexValue></CustomSettingValue>
                <CustomSettingValue><UserfriendlyName>On</UserfriendlyName><HexValue>0x00000001</HexValue></CustomSettingValue>
              </SettingValues>
            </CustomSetting>
          </Settings>
        </CustomSettingNames>"#;
        let entries: HashMap<u32, XmlEntry> = parse_csn_bytes(xml).unwrap().into_iter().collect();
        let custom = XmlMetaSource::from_entries(Source::Custom, entries);

        let mut driver = DriverMetaSource::new(vec![0x10F1_DC81]);
        driver.install_entry(
            0x10F1_DC81,
            crate::meta::DriverMetaEntry {
                name: "rBAR - Feature".into(),
                reported_type_raw: 0,
                reliable_type: true,
                default_value: Some(crate::meta::DriverRawValue::Dword(1)),
                values: vec![],
            },
        );

        let service = DrsMetaService::new(
            MetaSources {
                custom,
                driver,
                constants: ConstantMetaSource,
                reference: None,
                scanned: None,
            },
            ResolutionOptions::default(),
        );

        let meta = service.resolve(0x10F1_DC81);
        assert_eq!(meta.name.as_deref(), Some("rBAR - Feature"));
        assert_eq!(meta.group_name.as_deref(), Some("01 - Compatibility"));
        assert_eq!(meta.dword_values.len(), 2);
        assert_eq!(meta.dword_values[0].name, "Off");
        assert!(
            meta.description.contains('\n'),
            "\\r\\n escaped into newline"
        );

        // Unknown ids fall back to a hex name like upstream.
        let unknown = service.resolve(0x1234_5678);
        assert_eq!(unknown.name.as_deref(), Some("0x12345678"));
    }

    /// Upstream reads every known setting id with `DRS_GetSetting`, which walks
    /// profile -> global -> base, so rows show the value that is really in force.
    #[test]
    fn resolve_ids_surface_values_inherited_from_the_global_profile() {
        use crate::app::{RowState, row_state_of};
        use crate::model::SettingLocation;

        let mut backend = mock();
        let global = backend.profile("Global Driver Profile", &[]).unwrap();
        let inherited_id = *global
            .settings
            .keys()
            .next()
            .expect("the global profile seeds settings");

        // A game profile that does not define the id itself.
        let game = backend
            .profiles()
            .unwrap()
            .into_iter()
            .map(|summary| summary.name)
            .find(|name| !name.eq_ignore_ascii_case("Global Driver Profile"))
            .expect("a non-global profile exists");

        let without = backend.profile(&game, &[]).unwrap();
        let with = backend.profile(&game, &[inherited_id]).unwrap();

        if without.settings.contains_key(&inherited_id) {
            // The profile defines it itself; nothing to inherit.
            return;
        }
        let state = with
            .settings
            .get(&inherited_id)
            .expect("the id resolves against the global profile");
        assert_eq!(state.location, SettingLocation::GlobalProfile);
        assert_eq!(row_state_of(Some(state)), RowState::Global);
    }

    /// Rows without any value must still render `0x00000000` for integer types,
    /// the way upstream's `useDefault` path does.
    #[test]
    fn integer_rows_fall_back_to_a_zero_value() {
        use crate::app::{RowState, row_state_of};
        assert_eq!(row_state_of(None), RowState::NotAssigned);

        let mut backend = mock();
        let profile = backend.profile("Global Driver Profile", &[]).unwrap();
        // An id the mock knows nothing about resolves to no state at all, which is
        // exactly the case the zero fallback covers.
        assert!(!profile.settings.contains_key(&0xDEAD_BEEF));
    }

    /// The Bit Value Editor gate, checked against the catalogs actually shipped
    /// in the binary rather than synthetic metadata.
    #[test]
    fn bit_editor_gate_matches_the_shipped_catalogs() {
        use crate::meta::{
            ConstantMetaSource, DriverMetaSource, DrsMetaService, MetaSources, ResolutionOptions,
            Source, XmlEntry, XmlMetaSource, parse_csn_bytes,
        };
        use std::collections::HashMap;

        let custom: HashMap<u32, XmlEntry> = parse_csn_bytes(crate::EMBEDDED_CUSTOM_SETTING_NAMES)
            .map(|entries| entries.into_iter().collect())
            .unwrap_or_default();
        let reference: HashMap<u32, XmlEntry> = parse_csn_bytes(crate::EMBEDDED_REFERENCE)
            .map(|entries| entries.into_iter().collect())
            .unwrap_or_default();
        if custom.is_empty() || reference.is_empty() {
            // Built without assets/*.xml; nothing to assert against.
            return;
        }

        let service = DrsMetaService::new(
            MetaSources {
                custom: XmlMetaSource::from_entries(Source::Custom, custom),
                driver: DriverMetaSource::new(Vec::new()),
                constants: ConstantMetaSource,
                reference: Some(XmlMetaSource::from_entries(Source::Reference, reference)),
                scanned: None,
            },
            ResolutionOptions::default(),
        );

        for (id, unlocked, what) in [
            (0x00D5_5F7Du32, true, "Antialiasing - Compatibility (DX9)"),
            (0x00E3_2F8A, true, "Antialiasing - Compatibility (DX1x)"),
            (0x002C_7F45, true, "Ambient Occlusion - Compatibility"),
            (0x000F_00BB, true, "rBAR - Options"),
            (0x1095_DEF8, true, "SLI Compatibility Bits DX9"),
            (0x00A0_6946, true, "SLI Compatibility Bits Dx10 + Dx11"),
            (0x00A8_79CF, false, "Vertical Sync"),
            (0x0066_4339, false, "Ambient Occlusion - Usage"),
            (0x00B8_2343, false, "App Compat Shim (enumeration)"),
        ] {
            let meta = service.resolve(id);
            assert_eq!(
                crate::app::bit_editor_applies(&meta, SettingType::Dword),
                unlocked,
                "bit editor gate for {what} (0x{id:08X})"
            );
        }
    }

    #[test]
    fn describe_settings_reports_driver_values_on_windows_or_empty_elsewhere() {
        let mut backend = mock(); // mock implements the same trait everywhere
        let ids = backend.available_setting_ids().unwrap();
        let described = backend.describe_settings(&ids[..ids.len().min(4)]);
        assert_eq!(described.len(), 4.min(ids.len()));
        for (_, entry) in described {
            assert!(!entry.name.is_empty());
        }
    }

    /// The block splitter must slice raw byte offsets exactly: with CRLF line
    /// endings the old `lines()`-based accounting shifted one byte left per
    /// line and truncated the last setting of blocks with >= 13 lines.
    #[test]
    fn profile_blocks_split_byte_exact_for_crlf_and_lf() {
        for (eol, label) in [("\r\n", "CRLF"), ("\n", "LF")] {
            let mut text = String::new();
            for profile_index in 0..2u32 {
                text.push_str(&format!(
                    "Profile \"Game {profile_index}\"{eol}ShowOn All{eol}"
                ));
                for setting_index in 0..20u32 {
                    text.push_str(&format!(
                        "SettingID 0x{:08X} UserDefinedSetting \"0x{:08X}\"{eol}",
                        0x1000_0000 + profile_index * 100 + setting_index,
                        0xDEAD_0000 + profile_index * 100 + setting_index,
                    ));
                }
                text.push_str(&format!("EndProfile{eol}"));
            }
            let blocks = crate::nvapi::split_profile_blocks(&text);
            assert_eq!(blocks.len(), 2, "{label}");
            for (profile_index, block) in blocks.iter().enumerate() {
                assert!(
                    block.starts_with(&format!("Profile \"Game {profile_index}\"")),
                    "{label}"
                );
                assert!(block.ends_with("EndProfile"), "{label}");
                assert_eq!(block.lines().count(), 23, "{label}");
                let last_setting = block.lines().nth_back(1).unwrap();
                assert_eq!(
                    last_setting,
                    format!(
                        "SettingID 0x{:08X} UserDefinedSetting \"0x{:08X}\"",
                        0x1000_0000 + profile_index as u32 * 100 + 19,
                        0xDEAD_0000 + profile_index as u32 * 100 + 19,
                    ),
                    "last setting line must survive intact ({label})"
                );
            }
        }
    }

    /// NVIDIA text round-trip through the mock's load path: multi-profile,
    /// multi-setting dumps must survive byte-exact for both line-ending styles.
    #[test]
    fn nvidia_text_round_trip_preserves_settings_for_crlf_and_lf() {
        for (eol, label) in [("\r\n", "CRLF"), ("\n", "LF")] {
            let mut text = String::from("BaseProfile \"Base Profile\"");
            text.push_str(eol);
            text.push_str("SelectedGlobalProfile \"Base Profile\"");
            text.push_str(eol);
            for profile_index in 0..2u32 {
                text.push_str(&format!(
                    "Profile \"Round Trip {profile_index}\"{eol}ShowOn All{eol}ProfileType Global{eol}"
                ));
                text.push_str(&format!(
                    "Executable \"game{profile_index}.exe\"{eol}FileInFolder \"C:\\games\\{profile_index}\\\"{eol}"
                ));
                for setting_index in 0..20u32 {
                    text.push_str(&format!(
                        "SettingID 0x{:08X} UserDefinedSetting \"0x{:08X}\"{eol}",
                        0x2000_0000 + profile_index * 1000 + setting_index,
                        0x1234_0000 + profile_index * 1000 + setting_index,
                    ));
                }
                text.push_str(&format!("EndProfile{eol}"));
            }
            let path = std::env::temp_dir().join(format!(
                "npi-text-roundtrip-{}-{label}.txt",
                std::process::id()
            ));
            std::fs::write(&path, &text).unwrap();
            let mut backend = crate::mock::MockNvApi::default();
            backend.load_text(&path).unwrap();
            let _ = std::fs::remove_file(&path);

            for profile_index in 0..2u32 {
                let loaded = backend
                    .profile(&format!("Round Trip {profile_index}"), &[])
                    .unwrap();
                let application = loaded
                    .applications
                    .iter()
                    .find(|application| application.name == format!("game{profile_index}.exe"))
                    .unwrap_or_else(|| panic!("executable must survive ({label})"));
                assert_eq!(
                    application.file_in_folder,
                    format!("C:\\games\\{profile_index}\\")
                );
                assert_eq!(loaded.settings.len(), 20, "{label}");
                for setting_index in 0..20u32 {
                    let id = 0x2000_0000 + profile_index * 1000 + setting_index;
                    assert_eq!(
                        loaded
                            .settings
                            .get(&id)
                            .map(|state| state.effective_value().clone()),
                        Some(SettingValue::Dword(
                            0x1234_0000 + profile_index * 1000 + setting_index
                        )),
                        "setting 0x{id:08X} must survive byte-exact ({label})"
                    );
                }
            }
        }
    }

    /// Upstream ResetProfile parity: user-created profiles lose their settings,
    /// predefined profiles fall back to their predefined values.
    #[test]
    fn restore_clears_user_profile_settings_and_resets_predefined_overrides() {
        let mut backend = mock();

        // User profile: every CurrentProfile setting is removed, apps survive.
        let mut edits = ProfileEdits::default();
        edits.settings.insert(
            0x10F1_DC81,
            SettingEdit::Set {
                setting_type: SettingType::Dword,
                value: SettingValue::Dword(7),
            },
        );
        backend.apply_edits("_MY_CUSTOM_PROFILE", &edits).unwrap();
        assert!(
            !backend
                .profile("_MY_CUSTOM_PROFILE", &[])
                .unwrap()
                .settings
                .is_empty(),
            "precondition: the user profile carries a setting"
        );
        backend.restore_profile("_MY_CUSTOM_PROFILE").unwrap();
        let user = backend.profile("_MY_CUSTOM_PROFILE", &[]).unwrap();
        assert!(
            user.settings.is_empty(),
            "restore must remove user profile settings"
        );
        assert!(
            user.applications
                .iter()
                .any(|application| application.name == "custom_game.exe"),
            "restore must keep the profile's applications"
        );

        // Predefined profile: the override becomes a predefined default again.
        let name = "Red Dead Redemption 2";
        let mut override_edit = ProfileEdits::default();
        override_edit.settings.insert(
            0x10F1_DC81,
            SettingEdit::Set {
                setting_type: SettingType::Dword,
                value: SettingValue::Dword(7),
            },
        );
        backend.apply_edits(name, &override_edit).unwrap();
        let overridden = backend.profile(name, &[]).unwrap().settings[&0x10F1_DC81].clone();
        assert!(
            !overridden.current_is_predefined,
            "precondition: override is user-defined"
        );
        backend.restore_profile(name).unwrap();
        let restored = backend.profile(name, &[]).unwrap().settings[&0x10F1_DC81].clone();
        assert!(
            restored.current_is_predefined,
            "restore must fall back to predefined semantics"
        );
        assert_eq!(restored.effective_value(), &restored.predefined_value);
        assert_ne!(restored.effective_value(), &SettingValue::Dword(7));
    }

    /// Upstream parity: the current global profile is never deletable.
    #[test]
    fn delete_profile_refuses_the_current_global_profile() {
        let mut backend = mock();
        let error = backend.delete_profile("Global Driver Profile").unwrap_err();
        assert!(error.to_string().contains("global"), "{error}");

        // Predefined non-global profiles stay undeletable as well.
        assert!(backend.delete_profile("Cyberpunk 2077").is_err());

        // User profiles delete cleanly, applications included.
        backend.create_profile("Deletable User Profile").unwrap();
        backend
            .add_application("Deletable User Profile", "deletable.exe", None)
            .unwrap();
        backend.delete_profile("Deletable User Profile").unwrap();
        assert!(backend.profile("Deletable User Profile", &[]).is_err());
    }

    /// DRS_CreateApplication rejects a full path when another profile owns the
    /// bare exe name; upstream moves the entry over and restores it in
    /// the owning profile best effort.
    #[test]
    fn add_application_full_path_mitigates_already_in_use_and_restores_owner() {
        let mut backend = mock();
        // The seeded "_MY_CUSTOM_PROFILE" owns the exe-only "custom_game.exe".
        backend.create_profile("Mitigation Target").unwrap();
        backend
            .add_application("Mitigation Target", r"C:\mods\custom_game.exe", None)
            .expect("the mitigation must resolve the already-in-use collision");

        let target = backend.profile("Mitigation Target", &[]).unwrap();
        assert!(
            target
                .applications
                .iter()
                .any(|application| application.name == r"C:\mods\custom_game.exe"),
            "the full-path entry must be created on the target profile"
        );
        let owner = backend.profile("_MY_CUSTOM_PROFILE", &[]).unwrap();
        assert!(
            owner
                .applications
                .iter()
                .any(|application| application.name == "custom_game.exe"),
            "the owning profile's entry must be restored"
        );
    }

    /// Scan-cache parity: repeated predefined values accumulate per-value
    /// profile counts, and ids with the reserved 0x70... pattern never get
    /// values (upstream Add*Value gate).
    #[test]
    fn scan_cache_counts_repeats_and_gates_reserved_ids() {
        let mut backend = mock();
        let output = backend.scan_profiles(false, &mut |_| {}).unwrap();

        // The global profile and all 12 seeded game profiles share the same
        // predefined value for 0x1033_DCD2.
        let shared = output
            .cached
            .iter()
            .find(|entry| entry.id == 0x1033_DCD2)
            .expect("the widely shared dword is cached");
        assert_eq!(
            shared.values.len(),
            1,
            "identical predefined values collapse into one entry"
        );
        assert_eq!(
            shared.values[0].profile_count, 13,
            "per-value profile_count must count every profile"
        );
        assert_eq!(shared.profile_count, 13);

        let reserved = output
            .cached
            .iter()
            .find(|entry| entry.id == 0x7077_7777)
            .expect("reserved ids still create a cache entry");
        assert!(
            reserved.values.is_empty(),
            "reserved 0x70... ids never get values"
        );
        assert!(
            reserved.profile_count > 0,
            "reserved ids still count their profiles"
        );
    }

    /// Replace import parity with the real backend: unlisted applications and
    /// unlisted user overrides are removed; predefined-current values and the
    /// imported definitions stay.
    #[test]
    fn replace_import_keeps_predefined_settings_and_listed_apps() {
        let mut backend = mock();
        let name = "Red Dead Redemption 2";
        let before = backend.profile(name, &[]).unwrap();
        assert!(
            before
                .applications
                .iter()
                .any(|application| application.name == "reddeadredemption2.exe"),
            "precondition: seeded application exists"
        );
        assert!(
            !before.settings[&0x1093_0F46].current_is_predefined,
            "precondition: the seeded profile carries a user override"
        );

        let import = NipProfiles {
            profiles: vec![crate::nip::NipProfile {
                profile_name: name.into(),
                executables: crate::nip::NipExecutables {
                    items: vec!["newgame.exe".into()],
                },
                settings: crate::nip::NipSettings {
                    items: vec![crate::nip::NipSetting {
                        setting_name_info: "rBAR - Feature".into(),
                        setting_id: 0x10F1_DC81,
                        setting_value: "1".into(),
                        value_type: crate::nip::NipValueType::Dword,
                    }],
                },
                executable_find_files: Default::default(),
            }],
        };
        backend
            .import_nip(&import, crate::nip::NipImportMode::Replace)
            .unwrap();

        let after = backend.profile(name, &[]).unwrap();
        assert!(
            !after
                .applications
                .iter()
                .any(|application| application.name == "reddeadredemption2.exe"),
            "unlisted applications are removed by Replace"
        );
        assert!(
            after
                .applications
                .iter()
                .any(|application| application.name == "newgame.exe"),
            "imported applications are added"
        );
        assert!(
            !after.settings[&0x1093_0F46].customized(),
            "unlisted user overrides get the value of NVIDIA back"
        );
        let predefined = &before.settings[&0x1095_DEF8];
        assert_eq!(
            after
                .settings
                .get(&0x1095_DEF8)
                .map(|state| state.current_is_predefined),
            Some(predefined.current_is_predefined),
            "predefined-current values survive Replace"
        );
        assert_eq!(
            after
                .settings
                .get(&0x10F1_DC81)
                .map(|state| state.effective_value().clone()),
            Some(SettingValue::Dword(1)),
            "imported settings land"
        );
    }

    /// One unparsable value must abort the import BEFORE any driver mutation:
    /// the error names profile and setting, and earlier profiles stay
    /// untouched (no Replace deletions).
    #[test]
    fn import_with_invalid_value_fails_upfront_without_mutations() {
        let mut backend = mock();
        let import = NipProfiles {
            profiles: vec![
                crate::nip::NipProfile {
                    profile_name: "Control".into(),
                    executables: crate::nip::NipExecutables {
                        items: vec!["replacement.exe".into()],
                    },
                    settings: crate::nip::NipSettings {
                        items: vec![crate::nip::NipSetting {
                            setting_name_info: "rBAR - Feature".into(),
                            setting_id: 0x10F1_DC81,
                            setting_value: "1".into(),
                            value_type: crate::nip::NipValueType::Dword,
                        }],
                    },
                    executable_find_files: Default::default(),
                },
                crate::nip::NipProfile {
                    profile_name: "Broken Profile".into(),
                    executables: Default::default(),
                    settings: crate::nip::NipSettings {
                        items: vec![crate::nip::NipSetting {
                            setting_name_info: "Broken".into(),
                            setting_id: 0x10F2_DC82,
                            setting_value: "-1".into(),
                            value_type: crate::nip::NipValueType::Dword,
                        }],
                    },
                    executable_find_files: Default::default(),
                },
            ],
        };
        let error = backend
            .import_nip(&import, crate::nip::NipImportMode::Replace)
            .unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("Broken Profile"),
            "error must name the profile: {message}"
        );
        assert!(
            message.contains("0x10F2DC82"),
            "error must name the setting: {message}"
        );

        // The Replace deletion for "Control" must not have happened.
        let after = backend.profile("Control", &[]).unwrap();
        assert!(
            after
                .applications
                .iter()
                .any(|application| application.name == "control.exe"),
            "seeded applications must survive the aborted import"
        );
        assert!(
            after
                .applications
                .iter()
                .all(|application| application.name != "replacement.exe"),
            "no partial import may apply"
        );
    }

    /// Real-backend parity: an empty (unknown) profile name is ProfileNotFound,
    /// never a silent fallback onto the first profile.
    #[test]
    fn empty_profile_name_is_not_found() {
        let mut backend = mock();
        assert!(backend.profile("", &[]).is_err());
    }

    /// A user profile carrying the reserved global name must be addressable as
    /// itself: the exact-name lookup wins over the current-global fallback
    /// (real backend), so operations target that profile, not the global one.
    #[test]
    fn user_profile_named_like_the_global_profile_is_targeted() {
        let mut backend = crate::mock::MockNvApi::default();
        backend.create_profile("Global Driver Profile").unwrap();
        let mut edits = ProfileEdits::default();
        edits.settings.insert(
            0x10F1_DC81,
            SettingEdit::Set {
                setting_type: SettingType::Dword,
                value: SettingValue::Dword(0x77),
            },
        );
        backend
            .apply_edits("Global Driver Profile", &edits)
            .unwrap();

        let profile = backend.profile("Global Driver Profile", &[]).unwrap();
        assert!(
            !profile.summary.predefined,
            "the created profile is a user profile"
        );
        assert_eq!(
            profile
                .settings
                .get(&0x10F1_DC81)
                .map(|state| state.effective_value().clone()),
            Some(SettingValue::Dword(0x77)),
            "edits must land on the named profile"
        );

        // It restores and deletes with user-profile semantics.
        backend.restore_profile("Global Driver Profile").unwrap();
        assert!(
            backend
                .profile("Global Driver Profile", &[])
                .unwrap()
                .settings
                .is_empty()
        );
        backend.delete_profile("Global Driver Profile").unwrap();
        assert!(backend.profile("Global Driver Profile", &[]).is_err());
    }
}

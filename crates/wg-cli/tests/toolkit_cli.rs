//! Tests de bout en bout des commandes de la boîte à outils (docs/guides/cli.md) : binaire réel, sans TTY.
//! Seules les commandes sans effet de bord sont exercées ici ; les écritures système (réglages, vidages,
//! maintenance) sont couvertes par les tests unitaires des Use Cases et de l'adaptateur.

use assert_cmd::Command;
use predicates::str::contains;

fn wg() -> Command {
    Command::cargo_bin("wg").expect("wg binary must build")
}

#[test]
fn packs_lists_every_intent_with_its_command() {
    wg().arg("packs")
        .assert()
        .success()
        .stdout(contains("Vérifier l'état de mon PC"))
        .stdout(contains("wg free"));
}

#[test]
fn version_flag_prints_the_package_version() {
    let expected = concat!("wg ", env!("CARGO_PKG_VERSION"), "\n");
    for flag in ["--version", "-V"] {
        wg().arg(flag).assert().success().stdout(expected);
    }
}

#[test]
fn french_aliases_reach_the_same_commands() {
    wg().arg("aide-pc")
        .assert()
        .success()
        .stdout(contains("wg health"));
}

#[test]
fn size_reports_the_heaviest_child_first_in_json() {
    let root = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(root.path().join("big")).expect("mkdir");
    std::fs::write(root.path().join("big/blob.bin"), vec![0_u8; 4096]).expect("write");
    std::fs::write(root.path().join("small.txt"), b"x").expect("write");

    let output = wg()
        .args(["poids", root.path().to_str().expect("utf-8 path"), "--json"])
        .output()
        .expect("run wg size");
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(report["total_bytes"], 4097);
    assert_eq!(report["children"][0]["name"], "big");
}

#[test]
fn size_of_a_missing_directory_fails_cleanly() {
    wg().args(["size", "this/path/does/not/exist"])
        .assert()
        .failure()
        .stderr(contains("introuvable"));
}

#[test]
fn free_without_yes_outside_a_terminal_only_previews() {
    wg().args(["free", "--targets", "crash-dumps"])
        .assert()
        .success()
        .stdout(contains("relancez avec --yes"));
}

#[test]
fn unknown_pack_is_rejected_with_the_list_of_valid_ones() {
    wg().args(["tweak", "list", "--pack", "turbo"])
        .assert()
        .failure()
        .stderr(contains("speed-up"));
}

#[cfg(windows)]
#[test]
fn ram_lists_apps_and_protects_the_shell_running_the_test() {
    let output = wg()
        .args(["memoire", "list", "--json"])
        .output()
        .expect("run wg ram");
    assert!(output.status.success());
    let overview: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert!(overview["usage"]["total_bytes"].as_u64() > Some(0));
    let guardian = overview["apps"]
        .as_array()
        .expect("apps")
        .iter()
        .find(|app| app["id"] == "wg.exe")
        .expect("wg must list itself");
    assert_eq!(guardian["protection"], "workspace-guardian");
}

#[test]
fn ram_actions_without_yes_outside_a_terminal_do_nothing() {
    wg().args(["ram", "close", "does-not-exist"])
        .assert()
        .success()
        .stdout(contains("relancez avec --yes"));
}

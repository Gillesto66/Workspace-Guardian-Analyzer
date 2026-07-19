//! Test de bout en bout du binaire compilé `wg audit` (docs/09-roadmap-v2.md Phase 12) : exécute le
//! processus réel (`assert_cmd`), sans TTY ni interaction — la façon la plus proche de "testé dans un
//! conteneur minimal" disponible sans dépendre de Docker dans cet environnement. Vérifie le contrat de
//! code de sortie : 0 (sous le seuil ou sans seuil), 2 (seuil dépassé), jamais un panic ni un blocage en
//! attente d'une entrée interactive.

use assert_cmd::Command;
use predicates::str::contains;

/// Un fichier isolé directement à la racine n'est jamais un candidat (docs/02-architecture.md §4.1) —
/// seul un sous-dossier de premier niveau devient un candidat brut de taille. Le fichier doit donc vivre
/// sous un sous-dossier pour que `reclaimable_bytes` soit non nul.
fn write_fixture(dir: &std::path::Path) {
    let subdir = dir.join("some_folder");
    std::fs::create_dir_all(&subdir).expect("create fixture subdir");
    std::fs::write(subdir.join("blob.bin"), vec![0u8; 1024]).expect("write fixture file");
}

#[test]
fn audit_without_a_threshold_always_exits_zero() {
    let workspace = tempfile::tempdir().expect("tempdir");
    write_fixture(workspace.path());

    Command::cargo_bin("wg")
        .expect("wg binary must build")
        .args([
            "audit",
            workspace.path().to_str().unwrap(),
            "--format",
            "json",
        ])
        .assert()
        .success();
}

#[test]
fn audit_under_the_threshold_exits_zero() {
    let workspace = tempfile::tempdir().expect("tempdir");
    write_fixture(workspace.path());

    Command::cargo_bin("wg")
        .expect("wg binary must build")
        .args([
            "audit",
            workspace.path().to_str().unwrap(),
            "--format",
            "json",
            "--threshold-bytes",
            "999999999",
        ])
        .assert()
        .success();
}

#[test]
fn audit_over_the_threshold_exits_with_a_distinct_non_zero_code_and_a_clear_message() {
    let workspace = tempfile::tempdir().expect("tempdir");
    write_fixture(workspace.path());

    Command::cargo_bin("wg")
        .expect("wg binary must build")
        .args([
            "audit",
            workspace.path().to_str().unwrap(),
            "--format",
            "json",
            "--threshold-bytes",
            "1",
        ])
        .assert()
        .code(2)
        .stderr(contains("budget dépassé"));
}

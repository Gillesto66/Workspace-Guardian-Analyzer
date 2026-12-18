/// Avertissement sur la sortie d'erreur (la sortie standard reste du JSON exploitable) : un plafond atteint
/// n'est jamais silencieux.
pub(crate) fn warn_omitted_candidates(omitted: u64) {
    if omitted > 0 {
        eprintln!(
            "Attention : {omitted} candidat(s) supplémentaire(s) non listé(s) (plafond atteint) — \
             relancer sur un sous-dossier pour les voir."
        );
    }
}

pub mod audit;
pub mod clean;
pub mod profile;
pub mod report;
pub mod scan;
pub mod toolkit;

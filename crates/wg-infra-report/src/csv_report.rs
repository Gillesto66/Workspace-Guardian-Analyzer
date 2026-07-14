//! Export CSV (docs/06-roadmap.md Phase 4). Échappement RFC 4180 écrit à la main plutôt que via une
//! dépendance dédiée : la règle est courte et stable, et docs/08-dependances.md ne liste pas de crate CSV
//! parmi les dépendances retenues pour ce besoin.

use wg_domain::entities::CleanupCandidate;

use crate::labels::{category_label, kind_label, origin_label, risk_label};

const HEADER: &str = "path,kind,size_bytes,risk,category,origin,description";

pub fn generate(candidates: &[CleanupCandidate]) -> String {
    let mut output = String::new();
    output.push_str(HEADER);
    output.push('\n');

    for candidate in candidates {
        let row = [
            csv_escape(&candidate.path.to_string_lossy()),
            kind_label(candidate.kind).to_string(),
            candidate.size.0.to_string(),
            risk_label(candidate.risk).to_string(),
            category_label(candidate.category).to_string(),
            csv_escape(&origin_label(&candidate.origin)),
            csv_escape(&candidate.description),
        ];
        output.push_str(&row.join(","));
        output.push('\n');
    }

    output
}

/// Échappe un champ CSV selon RFC 4180 : entouré de guillemets dès qu'il contient une virgule, un
/// guillemet ou un saut de ligne ; un guillemet interne est doublé.
fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_fields_containing_commas_and_quotes() {
        assert_eq!(csv_escape("plain"), "plain");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(csv_escape("line1\nline2"), "\"line1\nline2\"");
    }
}

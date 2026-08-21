//! Rapport HTML autonome (docs/06-roadmap.md Phase 4, docs/08-dependances.md : `askama`, templates
//! vérifiés à la compilation). Aucune dépendance JS runtime — un seul fichier HTML, ouvrable hors ligne.

use askama::Template;

use wg_domain::entities::{CleanupCandidate, ScanSession};
use wg_domain::errors::DomainError;
use wg_domain::ports::ReportBranding;
use wg_domain::value_objects::FileSize;

use crate::labels::{category_label, kind_label, origin_label, risk_label};

#[derive(Template)]
#[template(
    ext = "html",
    source = r#"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<title>Rapport Workspace Guardian — {{ session_id }}</title>
<style>
  body { font-family: -apple-system, Segoe UI, sans-serif; margin: 2rem; color: #1a1a1a; }
  h1 { font-size: 1.4rem; }
  table { border-collapse: collapse; width: 100%; margin-top: 1rem; }
  th, td { border: 1px solid #ddd; padding: 0.4rem 0.6rem; text-align: left; font-size: 0.9rem; }
  th { background: #f2f2f2; }
  .risk-safe { color: #1a7f37; font-weight: 600; }
  .risk-review-recommended { color: #9a6700; font-weight: 600; }
  .risk-advanced { color: #005ac2; font-weight: 600; }
  .risk-high-risk { color: #cf222e; font-weight: 600; }
  .summary { display: flex; gap: 2rem; margin: 1rem 0; }
  .summary div { background: #f6f8fa; padding: 0.6rem 1rem; border-radius: 6px; }
  .custom-header, .custom-footer { margin-bottom: 1rem; }
</style>
</head>
<body>
{%- if let Some(header) = custom_header %}
<div class="custom-header">{{ header|safe }}</div>
{%- endif %}
<h1>Rapport de scan — session {{ session_id }}</h1>
<p>Racines : {{ roots }}</p>
<div class="summary">
  <div>Fichiers scannés : {{ files_scanned }}</div>
  <div>Répertoires scannés : {{ directories_scanned }}</div>
  <div>Candidats : {{ candidates_found }}</div>
  <div>Espace récupérable : {{ reclaimable_human }}</div>
</div>
<table>
<thead>
<tr><th>Chemin</th><th>Type</th><th>Taille</th><th>Risque</th><th>Catégorie</th><th>Origine</th><th>Description</th></tr>
</thead>
<tbody>
{% for row in rows %}
<tr>
  <td>{{ row.path }}</td>
  <td>{{ row.kind }}</td>
  <td>{{ row.size_human }}</td>
  <td class="risk-{{ row.risk }}">{{ row.risk }}</td>
  <td>{{ row.category }}</td>
  <td>{{ row.origin }}</td>
  <td>{{ row.description }}</td>
</tr>
{% endfor %}
</tbody>
</table>
{%- if let Some(footer) = custom_footer %}
<div class="custom-footer">{{ footer|safe }}</div>
{%- endif %}
</body>
</html>"#
)]
struct ReportTemplate {
    session_id: String,
    roots: String,
    files_scanned: u64,
    directories_scanned: u64,
    candidates_found: u64,
    reclaimable_human: String,
    rows: Vec<CandidateRow>,
    custom_header: Option<String>,
    custom_footer: Option<String>,
}

struct CandidateRow {
    path: String,
    kind: &'static str,
    size_human: String,
    risk: &'static str,
    category: &'static str,
    origin: String,
    description: String,
}

pub fn generate(
    session: &ScanSession,
    candidates: &[CleanupCandidate],
) -> Result<String, DomainError> {
    generate_with_branding(session, candidates, &ReportBranding::default())
}

/// Additif (Phase 10, docs/09-roadmap-v2.md) : mêmes garanties que [`generate`], avec un en-tête/pied de
/// page HTML injecté tel quel — contenu de confiance (l'utilisateur génère et ouvre son propre rapport
/// localement), jamais assaini côté moteur : `|safe` désactive l'échappement HTML par défaut d'askama.
pub fn generate_with_branding(
    session: &ScanSession,
    candidates: &[CleanupCandidate],
    branding: &ReportBranding,
) -> Result<String, DomainError> {
    let rows = candidates
        .iter()
        .map(|candidate| CandidateRow {
            path: candidate.path.to_string_lossy().into_owned(),
            kind: kind_label(candidate.kind),
            size_human: candidate.size.human_readable(),
            risk: risk_label(candidate.risk),
            category: category_label(candidate.category),
            origin: origin_label(&candidate.origin),
            description: candidate.description.clone(),
        })
        .collect();

    let template = ReportTemplate {
        session_id: session.id.0.to_string(),
        roots: session
            .roots
            .iter()
            .map(|root| root.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(", "),
        files_scanned: session.stats.files_scanned,
        directories_scanned: session.stats.directories_scanned,
        candidates_found: session.stats.candidates_found,
        reclaimable_human: FileSize::bytes(session.stats.reclaimable_bytes).human_readable(),
        rows,
        custom_header: branding.header_html.clone(),
        custom_footer: branding.footer_html.clone(),
    };

    template
        .render()
        .map_err(|error| DomainError::Unexpected(error.to_string()))
}

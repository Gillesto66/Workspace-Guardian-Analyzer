//! "Vérifier l'état de mon PC" en présentation animée autonome : un fichier HTML unique, hors ligne,
//! sans dépendance, qui enchaîne cinq diapositives (score, système, stockage, contrôles,
//! recommandations). Utilisé par `wg health --presentation` et par l'export de l'application desktop.
//!
//! Les libellés français exposés ici ([`check_label`], [`pack_label`], [`measure_text`]) sont aussi ceux
//! de la sortie texte de la CLI : une seule source pour les deux présentations en français.

use askama::Template;
use wg_domain::errors::DomainError;
use wg_domain::toolkit::actions::ActionPack;
use wg_domain::toolkit::directory_size::share_per_mille;
use wg_domain::toolkit::health::{
    HealthCheckId, HealthGrade, HealthMeasure, HealthReport, HealthStatus,
};
use wg_domain::value_objects::FileSize;

pub fn check_label(id: HealthCheckId) -> &'static str {
    match id {
        HealthCheckId::SystemDiskSpace => "Espace libre du disque système",
        HealthCheckId::MemoryPressure => "Mémoire utilisée",
        HealthCheckId::Uptime => "Temps depuis le dernier redémarrage",
        HealthCheckId::StartupLoad => "Programmes lancés au démarrage",
        HealthCheckId::ReclaimableSpace => "Espace récupérable",
        HealthCheckId::Antivirus => "Protection antivirus",
        HealthCheckId::Firewall => "Pare-feu",
        HealthCheckId::PendingReboot => "Redémarrage en attente",
    }
}

pub fn pack_label(pack: ActionPack) -> &'static str {
    match pack {
        ActionPack::CheckHealth => "Vérifier l'état de mon PC",
        ActionPack::FreeSpace => "Libérer de l'espace",
        ActionPack::FreeMemory => "Libérer de la RAM",
        ActionPack::SpeedUp => "Accélérer mon PC",
        ActionPack::Privacy => "Protéger ma vie privée",
        ActionPack::Repair => "Réparer Windows",
        ActionPack::Personalize => "Personnaliser Windows",
        ActionPack::Apps => "Gérer mes applications",
    }
}

/// Commande CLI qui ouvre le pack correspondant.
pub fn pack_command(pack: ActionPack) -> &'static str {
    match pack {
        ActionPack::CheckHealth => "wg health",
        ActionPack::FreeSpace => "wg free",
        ActionPack::FreeMemory => "wg ram",
        ActionPack::SpeedUp => "wg tweak list --pack speed-up",
        ActionPack::Privacy => "wg tweak list --pack privacy",
        ActionPack::Repair => "wg maintenance list --pack repair",
        ActionPack::Personalize => "wg tweak list --pack personalize",
        ActionPack::Apps => "wg apps list",
    }
}

pub fn status_label(status: HealthStatus) -> &'static str {
    match status {
        HealthStatus::Good => "OK",
        HealthStatus::Unknown => "Inconnu",
        HealthStatus::Warning => "À surveiller",
        HealthStatus::Critical => "Critique",
    }
}

pub fn grade_label(grade: HealthGrade) -> &'static str {
    match grade {
        HealthGrade::Excellent => "Excellent état",
        HealthGrade::Good => "Bon état",
        HealthGrade::Fair => "État moyen",
        HealthGrade::Poor => "Mauvais état",
    }
}

pub fn duration_text(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3600;
    let minutes = (seconds % 3600) / 60;
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes:02} min"),
        _ => format!("{days} j {hours} h"),
    }
}

pub fn measure_text(measure: &HealthMeasure) -> String {
    match measure {
        HealthMeasure::Percent(value) => format!("{value} %"),
        HealthMeasure::Bytes(value) => FileSize::bytes(*value).human_readable(),
        HealthMeasure::Seconds(value) => duration_text(*value),
        HealthMeasure::Count(value) => value.to_string(),
        HealthMeasure::Enabled(true) => "Activé".to_string(),
        HealthMeasure::Enabled(false) => "Désactivé".to_string(),
        HealthMeasure::Unavailable => "Non disponible".to_string(),
    }
}

fn status_class(status: HealthStatus) -> &'static str {
    match status {
        HealthStatus::Good => "good",
        HealthStatus::Unknown => "unknown",
        HealthStatus::Warning => "warning",
        HealthStatus::Critical => "critical",
    }
}

struct CheckRow {
    label: &'static str,
    value: String,
    status: &'static str,
    status_class: &'static str,
}

struct DiskRow {
    name: String,
    used: String,
    total: String,
    used_per_mille: u16,
    free_percent: u8,
}

struct Recommendation {
    check: String,
    pack: &'static str,
    command: &'static str,
    status_class: &'static str,
}

#[derive(Template)]
#[template(
    ext = "html",
    source = r##"<!DOCTYPE html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>État de mon PC — {{ hostname }}</title>
<style>
  :root { --bg:#0b1220; --panel:#111a2e; --line:#24314d; --text:#e6ecf8; --muted:#9aa7bf;
          --primary:#adc6ff; --good:#4edea3; --warning:#ffb95f; --critical:#ffb4ab; --unknown:#9aa7bf; }
  * { box-sizing:border-box; }
  html,body { margin:0; height:100%; background:var(--bg); color:var(--text);
              font-family:"Geist","Segoe UI",system-ui,sans-serif; }
  .deck { position:relative; height:100vh; overflow:hidden; }
  .slide { position:absolute; inset:0; padding:7vh 8vw; display:flex; flex-direction:column; justify-content:center;
           opacity:0; transform:translateX(4vw); transition:opacity .6s ease, transform .6s ease; pointer-events:none; }
  .slide.active { opacity:1; transform:none; pointer-events:auto; }
  .slide.active .rise { animation:rise .7s ease both; }
  .slide.active .rise:nth-child(2) { animation-delay:.12s } .slide.active .rise:nth-child(3) { animation-delay:.24s }
  .slide.active .rise:nth-child(4) { animation-delay:.36s } .slide.active .rise:nth-child(5) { animation-delay:.48s }
  @keyframes rise { from { opacity:0; transform:translateY(18px) } to { opacity:1; transform:none } }
  .eyebrow { text-transform:uppercase; letter-spacing:.14em; font-size:.8rem; color:var(--muted); margin:0 0 .6rem; }
  h1 { font-size:clamp(2rem,4.5vw,3.6rem); margin:0 0 1rem; letter-spacing:-.02em; }
  h2 { font-size:clamp(1.6rem,3vw,2.4rem); margin:0 0 2rem; letter-spacing:-.01em; }
  .cover { display:flex; align-items:center; gap:6vw; }
  .ring { width:min(34vh,300px); height:min(34vh,300px); }
  .ring circle { fill:none; stroke-width:14; }
  .ring .track { stroke:var(--line); }
  .ring .value { stroke:var(--primary); stroke-linecap:round; transform:rotate(-90deg); transform-origin:50% 50%;
                 stroke-dasharray:578; stroke-dashoffset:578; transition:stroke-dashoffset 1.6s cubic-bezier(.2,.8,.2,1) .3s; }
  .slide.active .ring .value { stroke-dashoffset:{{ ring_offset }}; }
  .ring text { fill:var(--text); font-size:64px; font-weight:700; text-anchor:middle; dominant-baseline:central; }
  .grade { font-size:1.4rem; color:var(--primary); margin:0; }
  .grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(240px,1fr)); gap:1.2rem; }
  .card { background:var(--panel); border:1px solid var(--line); border-radius:14px; padding:1.3rem 1.5rem; }
  .card .k { color:var(--muted); font-size:.85rem; margin:0 0 .4rem; }
  .card .v { font-size:1.5rem; font-weight:600; margin:0; }
  .bar { height:10px; background:var(--line); border-radius:6px; overflow:hidden; margin-top:.8rem; }
  .bar i { display:block; height:100%; width:0; background:var(--primary); border-radius:6px; transition:width 1.2s ease .4s; }
  .slide.active .bar i { width:var(--w); }
  .checks { display:grid; gap:.7rem; }
  .check { display:flex; align-items:center; justify-content:space-between; gap:1rem; background:var(--panel);
           border:1px solid var(--line); border-radius:12px; padding:.9rem 1.2rem; }
  .pill { font-size:.8rem; font-weight:600; padding:.25rem .7rem; border-radius:999px; border:1px solid currentColor; white-space:nowrap; }
  .good { color:var(--good) } .warning { color:var(--warning) } .critical { color:var(--critical) } .unknown { color:var(--unknown) }
  .reco { display:flex; gap:1rem; align-items:flex-start; }
  .reco code { font-family:"JetBrains Mono",Consolas,monospace; background:#0a1426; border:1px solid var(--line);
               border-radius:6px; padding:.15rem .5rem; color:var(--primary); }
  .dot { width:10px; height:10px; border-radius:50%; background:currentColor; margin-top:.45rem; flex:none; }
  .nav { position:fixed; bottom:2.2vh; left:8vw; right:8vw; display:flex; align-items:center; gap:1rem; color:var(--muted); font-size:.85rem; }
  .progress { flex:1; height:3px; background:var(--line); border-radius:2px; overflow:hidden; }
  .progress i { display:block; height:100%; background:var(--primary); width:0; }
  button { background:none; border:1px solid var(--line); color:var(--text); border-radius:8px; padding:.35rem .8rem; cursor:pointer; font:inherit; }
  button:hover { border-color:var(--primary); }
  @media (prefers-reduced-motion: reduce) { .slide, .bar i, .ring .value { transition:none } .slide.active .rise { animation:none } }
</style>
</head>
<body>
<main class="deck">
  <section class="slide active">
    <div class="cover">
      <svg class="ring rise" viewBox="0 0 220 220" role="img" aria-label="Score {{ score }} sur 100">
        <circle class="track" cx="110" cy="110" r="92"></circle>
        <circle class="value" cx="110" cy="110" r="92"></circle>
        <text x="110" y="110">{{ score }}</text>
      </svg>
      <div>
        <p class="eyebrow rise">Workspace Guardian · Vérifier l'état de mon PC</p>
        <h1 class="rise">{{ hostname }}</h1>
        <p class="grade rise">{{ grade }} — {{ issue_count }} point(s) à traiter</p>
        <p class="eyebrow rise" style="margin-top:1.5rem">{{ generated_at }}</p>
      </div>
    </div>
  </section>

  <section class="slide">
    <p class="eyebrow">Système</p>
    <h2>{{ os_name }}</h2>
    <div class="grid">
      <div class="card rise"><p class="k">Processeur</p><p class="v">{{ cpu_cores }} cœurs</p><p class="k" style="margin-top:.4rem">{{ cpu_brand }}</p></div>
      <div class="card rise"><p class="k">Utilisation processeur</p><p class="v">{{ cpu_usage }} %</p><div class="bar"><i style="--w:{{ cpu_usage }}%"></i></div></div>
      <div class="card rise"><p class="k">Mémoire</p><p class="v">{{ memory_used }} / {{ memory_total }}</p><div class="bar"><i style="--w:{{ memory_percent }}%"></i></div></div>
      <div class="card rise"><p class="k">Allumé depuis</p><p class="v">{{ uptime }}</p></div>
    </div>
  </section>

  <section class="slide">
    <p class="eyebrow">Stockage</p>
    <h2>Disques</h2>
    <div class="grid">
    {% for disk in disks %}
      <div class="card rise"><p class="k">{{ disk.name }}</p><p class="v">{{ disk.free_percent }} % libre</p>
        <div class="bar"><i style="--w:{{ disk.used_per_mille / 10 }}%"></i></div>
        <p class="k" style="margin-top:.6rem">{{ disk.used }} utilisés sur {{ disk.total }}</p></div>
    {% endfor %}
    </div>
  </section>

  <section class="slide">
    <p class="eyebrow">Diagnostic</p>
    <h2>{{ checks.len() }} contrôles</h2>
    <div class="checks">
    {% for check in checks %}
      <div class="check rise"><span>{{ check.label }}</span><span style="display:flex;gap:1rem;align-items:center"><span>{{ check.value }}</span><span class="pill {{ check.status_class }}">{{ check.status }}</span></span></div>
    {% endfor %}
    </div>
  </section>

  <section class="slide">
    <p class="eyebrow">Recommandations</p>
    {% if recommendations.is_empty() %}
    <h2>Rien à corriger. Votre PC est en forme.</h2>
    {% else %}
    <h2>Ce que Workspace Guardian vous propose</h2>
    <div class="checks">
    {% for reco in recommendations %}
      <div class="card reco rise"><span class="dot {{ reco.status_class }}"></span>
        <div><p class="v" style="font-size:1.15rem">{{ reco.pack }}</p><p class="k" style="margin-top:.3rem">{{ reco.check }} · <code>{{ reco.command }}</code></p></div></div>
    {% endfor %}
    </div>
    {% endif %}
  </section>
</main>
<nav class="nav">
  <button type="button" id="prev" aria-label="Diapositive précédente">←</button>
  <div class="progress"><i id="bar"></i></div>
  <span id="count"></span>
  <button type="button" id="play" aria-label="Lecture / pause">⏸</button>
  <button type="button" id="next" aria-label="Diapositive suivante">→</button>
</nav>
<script>
(() => {
  const slides = [...document.querySelectorAll('.slide')];
  const bar = document.getElementById('bar'), count = document.getElementById('count'), play = document.getElementById('play');
  const duration = 7000; let index = 0, started = performance.now(), paused = false;
  const show = (next) => { index = (next + slides.length) % slides.length; slides.forEach((s, i) => s.classList.toggle('active', i === index));
    count.textContent = (index + 1) + ' / ' + slides.length; started = performance.now(); };
  const tick = (now) => { if (!paused) { const ratio = Math.min((now - started) / duration, 1);
      bar.style.width = ((index + ratio) / slides.length * 100) + '%'; if (ratio >= 1 && index < slides.length - 1) show(index + 1); }
    requestAnimationFrame(tick); };
  document.getElementById('next').onclick = () => show(index + 1);
  document.getElementById('prev').onclick = () => show(index - 1);
  play.onclick = () => { paused = !paused; play.textContent = paused ? '▶' : '⏸'; started = performance.now(); };
  document.addEventListener('keydown', (e) => { if (e.key === 'ArrowRight' || e.key === ' ') show(index + 1);
    if (e.key === 'ArrowLeft') show(index - 1); });
  show(0); requestAnimationFrame(tick);
})();
</script>
</body>
</html>"##
)]
struct PresentationTemplate {
    hostname: String,
    generated_at: String,
    score: u8,
    ring_offset: u32,
    grade: &'static str,
    issue_count: usize,
    os_name: String,
    cpu_brand: String,
    cpu_cores: usize,
    cpu_usage: u32,
    memory_used: String,
    memory_total: String,
    memory_percent: u8,
    uptime: String,
    disks: Vec<DiskRow>,
    checks: Vec<CheckRow>,
    recommendations: Vec<Recommendation>,
}

/// Circonférence du cercle de score (r = 92) arrondie, utilisée par `stroke-dasharray`.
const RING_CIRCUMFERENCE: u32 = 578;

fn recommendations(report: &HealthReport) -> Vec<Recommendation> {
    report
        .recommendations
        .iter()
        .map(|reco| Recommendation {
            check: reco
                .checks
                .iter()
                .map(|id| check_label(*id))
                .collect::<Vec<_>>()
                .join(" · "),
            pack: pack_label(reco.pack),
            command: pack_command(reco.pack),
            status_class: status_class(reco.severity),
        })
        .collect()
}

pub fn generate(report: &HealthReport) -> Result<String, DomainError> {
    let snapshot = &report.snapshot;
    let template = PresentationTemplate {
        hostname: snapshot.hostname.clone(),
        generated_at: report.generated_at.format("%d/%m/%Y %H:%M UTC").to_string(),
        score: report.score,
        ring_offset: RING_CIRCUMFERENCE - RING_CIRCUMFERENCE * u32::from(report.score) / 100,
        grade: grade_label(report.grade),
        issue_count: report.issues().len(),
        os_name: snapshot.os_name.clone(),
        cpu_brand: snapshot.cpu_brand.clone(),
        cpu_cores: snapshot.cpu_cores,
        cpu_usage: snapshot.cpu_usage_percent.clamp(0.0, 100.0).round() as u32,
        memory_used: FileSize::bytes(snapshot.memory_used_bytes).human_readable(),
        memory_total: FileSize::bytes(snapshot.memory_total_bytes).human_readable(),
        memory_percent: snapshot.memory_used_percent(),
        uptime: duration_text(snapshot.uptime_seconds),
        disks: snapshot
            .disks
            .iter()
            .map(|disk| DiskRow {
                name: if disk.label.is_empty() {
                    disk.mount_point.clone()
                } else {
                    format!("{} ({})", disk.mount_point, disk.label)
                },
                used: FileSize::bytes(disk.used_bytes()).human_readable(),
                total: FileSize::bytes(disk.total_bytes).human_readable(),
                used_per_mille: share_per_mille(disk.used_bytes(), disk.total_bytes),
                free_percent: disk.free_percent(),
            })
            .collect(),
        checks: report
            .checks
            .iter()
            .map(|check| CheckRow {
                label: check_label(check.id),
                value: measure_text(&check.measure),
                status: status_label(check.status),
                status_class: status_class(check.status),
            })
            .collect(),
        recommendations: recommendations(report),
    };
    template
        .render()
        .map_err(|error| DomainError::Unexpected(error.to_string()))
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use wg_domain::toolkit::health::{evaluate_health, HealthSignals};
    use wg_domain::toolkit::system::{DiskUsage, SecurityStatus, SystemSnapshot};

    use super::*;

    fn report() -> HealthReport {
        let snapshot = SystemSnapshot {
            os_name: "Windows 11 <Pro>".to_string(),
            os_version: "11".to_string(),
            hostname: "poste-dev".to_string(),
            cpu_brand: "CPU".to_string(),
            cpu_cores: 8,
            cpu_usage_percent: 33.4,
            memory_total_bytes: 16 << 30,
            memory_used_bytes: 8 << 30,
            uptime_seconds: 90_000,
            disks: vec![DiskUsage {
                mount_point: "C:\\".to_string(),
                label: "OS".to_string(),
                total_bytes: 100 << 30,
                available_bytes: 5 << 30,
                is_system: true,
            }],
            security: SecurityStatus::default(),
        };
        evaluate_health(snapshot, HealthSignals::default(), Utc::now())
    }

    #[test]
    fn renders_every_slide_and_escapes_system_strings() {
        let html = generate(&report()).unwrap();
        assert_eq!(html.matches("<section class=\"slide").count(), 5);
        assert!(html.contains("Windows 11 &lt;Pro&gt;"));
        assert!(html.contains("Libérer de l&#x27;espace") || html.contains("Libérer de l'espace"));
        assert!(html.contains("wg free"));
    }

    #[test]
    fn durations_are_human_readable() {
        assert_eq!(duration_text(59), "0 min");
        assert_eq!(duration_text(3_660), "1 h 01 min");
        assert_eq!(duration_text(90_000), "1 j 1 h");
    }
}

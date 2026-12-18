//! Commandes de la boîte à outils PC (docs/guides/cli.md). Chaque commande porte un nom technique
//! anglais, cohérent avec `scan`/`clean`/`report`, et un alias français nommé par l'intention
//! (`wg verifier`, `wg liberer`…).

pub mod free;
pub mod health;
pub mod inventory;
pub mod maintenance;
mod output;
pub mod ram;
pub mod size;
pub mod tweak;

use wg_domain::toolkit::actions::ActionPack;
use wg_infra_report::health_presentation::{pack_command, pack_label};

/// `wg packs` : les packs d'actions et la commande qui ouvre chacun.
pub fn run_packs() {
    println!();
    println!("  Packs d'actions Workspace Guardian");
    println!();
    for pack in ActionPack::ALL {
        println!("  {:<30} {}", pack_label(pack), pack_command(pack));
    }
    println!("  {:<30} wg size <dossier>", "Peser un répertoire");
    println!("  {:<30} wg startup list", "Programmes au démarrage");
    println!(
        "  {:<30} wg services list --optional",
        "Services optionnels"
    );
    println!("  {:<30} wg journal", "Historique des actions");
    println!();
}

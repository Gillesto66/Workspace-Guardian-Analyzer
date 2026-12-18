//! Catalogue figé des réglages Windows (packs Vie privée, Accélérer, Personnaliser).
//!
//! Chaque réglage est une liste d'écritures registre documentées par Microsoft (stratégies de groupe ou
//! clés des Paramètres). Un réglage est "activé" quand toutes ses valeurs `on` sont présentes ; le
//! désactiver écrit `off`, ou supprime la valeur quand `off` vaut `None` (retour au défaut Windows).

use wg_domain::toolkit::actions::ActionPack;

use super::registry::Hive;

#[derive(Debug, Clone, Copy)]
pub enum Value {
    Dword(u32),
    Text(&'static str),
}

#[derive(Debug, Clone, Copy)]
pub struct RegEdit {
    pub hive: Hive,
    pub path: &'static str,
    pub name: &'static str,
    pub on: Value,
    pub off: Option<Value>,
}

#[derive(Debug)]
pub struct TweakDef {
    pub id: &'static str,
    pub pack: ActionPack,
    pub label: &'static str,
    pub description: &'static str,
    pub requires_restart: bool,
    pub recommended: bool,
    pub edits: &'static [RegEdit],
    /// Clé supprimée en entier à la désactivation (menu contextuel classique : c'est la présence de la
    /// clé, pas sa valeur, qui active le comportement).
    pub key_removed_when_off: Option<(Hive, &'static str)>,
}

impl TweakDef {
    pub fn requires_admin(&self) -> bool {
        self.edits
            .iter()
            .any(|edit| edit.hive == Hive::LocalMachine)
    }
}

const HKCU: Hive = Hive::CurrentUser;
const HKLM: Hive = Hive::LocalMachine;

const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";
const ADVANCED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";
const CLASSIC_MENU_KEY: &str = "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
const CLASSIC_MENU_SERVER: &str =
    "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\InprocServer32";

const fn edit(
    hive: Hive,
    path: &'static str,
    name: &'static str,
    on: Value,
    off: Option<Value>,
) -> RegEdit {
    RegEdit {
        hive,
        path,
        name,
        on,
        off,
    }
}

const fn dword_toggle(
    hive: Hive,
    path: &'static str,
    name: &'static str,
    on: u32,
    off: u32,
) -> RegEdit {
    edit(hive, path, name, Value::Dword(on), Some(Value::Dword(off)))
}

const fn policy(hive: Hive, path: &'static str, name: &'static str, on: u32) -> RegEdit {
    edit(hive, path, name, Value::Dword(on), None)
}

const fn tweak(
    id: &'static str,
    pack: ActionPack,
    label: &'static str,
    description: &'static str,
    recommended: bool,
    edits: &'static [RegEdit],
) -> TweakDef {
    TweakDef {
        id,
        pack,
        label,
        description,
        requires_restart: false,
        recommended,
        edits,
        key_removed_when_off: None,
    }
}

const fn with_restart(mut def: TweakDef) -> TweakDef {
    def.requires_restart = true;
    def
}

use ActionPack::{Personalize, Privacy, SpeedUp};

pub static TWEAKS: &[TweakDef] = &[
    // --- Vie privée ---------------------------------------------------------------------------------
    tweak(
        "advertising-id",
        Privacy,
        "Désactiver l'identifiant publicitaire",
        "Les applications ne peuvent plus suivre votre activité pour personnaliser les publicités.",
        true,
        &[dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", 0, 1)],
    ),
    tweak(
        "tailored-experiences",
        Privacy,
        "Désactiver les expériences personnalisées",
        "Microsoft n'utilise plus vos données de diagnostic pour vous proposer conseils et publicités.",
        true,
        &[dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0, 1)],
    ),
    tweak(
        "start-suggestions",
        Privacy,
        "Masquer les suggestions et applis sponsorisées",
        "Plus de suggestions dans Démarrer et les Paramètres, plus d'installation silencieuse d'applis promues.",
        true,
        &[
            dword_toggle(HKCU, CDM, "SystemPaneSuggestionsEnabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-338388Enabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-338393Enabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-353694Enabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-353696Enabled", 0, 1),
            dword_toggle(HKCU, CDM, "SilentInstalledAppsEnabled", 0, 1),
        ],
    ),
    tweak(
        "lock-screen-tips",
        Privacy,
        "Écran de verrouillage sans publicité",
        "Retire les astuces, anecdotes et promotions affichées sur l'écran de verrouillage.",
        true,
        &[
            dword_toggle(HKCU, CDM, "RotatingLockScreenOverlayEnabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-338387Enabled", 0, 1),
        ],
    ),
    tweak(
        "tips-notifications",
        Privacy,
        "Couper les notifications d'astuces",
        "Plus de notifications « Tirez le meilleur parti de Windows » ni de suggestions de configuration.",
        true,
        &[
            dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\Windows.SystemToast.Suggested", "Enabled", 0, 1),
            dword_toggle(HKCU, CDM, "SubscribedContent-338389Enabled", 0, 1),
            dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", "ScoobeSystemSettingEnabled", 0, 1),
        ],
    ),
    tweak(
        "web-search-start",
        Privacy,
        "Recherche locale uniquement dans Démarrer",
        "La recherche du menu Démarrer n'envoie plus vos saisies à Bing. Effet après redémarrage de l'Explorateur.",
        true,
        &[
            policy(HKCU, "Software\\Policies\\Microsoft\\Windows\\Explorer", "DisableSearchBoxSuggestions", 1),
            dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Search", "BingSearchEnabled", 0, 1),
        ],
    ),
    tweak(
        "input-personalization",
        Privacy,
        "Ne pas collecter la frappe et l'écriture",
        "Windows cesse d'apprendre de votre saisie clavier, de votre écriture manuscrite et de vos contacts.",
        true,
        &[
            dword_toggle(HKCU, "Software\\Microsoft\\InputPersonalization", "RestrictImplicitTextCollection", 1, 0),
            dword_toggle(HKCU, "Software\\Microsoft\\InputPersonalization", "RestrictImplicitInkCollection", 1, 0),
            dword_toggle(HKCU, "Software\\Microsoft\\InputPersonalization\\TrainedDataStore", "HarvestContacts", 0, 1),
        ],
    ),
    tweak(
        "online-speech",
        Privacy,
        "Désactiver la reconnaissance vocale en ligne",
        "La voix n'est plus envoyée aux services cloud de Microsoft.",
        false,
        &[dword_toggle(HKCU, "Software\\Microsoft\\Speech_OneCore\\Settings\\OnlineSpeechPrivacy", "HasAccepted", 0, 1)],
    ),
    tweak(
        "telemetry",
        Privacy,
        "Réduire la télémétrie au minimum",
        "Stratégie « Autoriser les données de diagnostic » au niveau le plus bas autorisé par votre édition.",
        true,
        &[policy(HKLM, "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection", "AllowTelemetry", 0)],
    ),
    tweak(
        "activity-history",
        Privacy,
        "Désactiver l'historique des activités",
        "Windows n'enregistre ni ne synchronise plus la chronologie de vos applications et fichiers.",
        true,
        &[
            policy(HKLM, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "EnableActivityFeed", 0),
            policy(HKLM, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "PublishUserActivities", 0),
            policy(HKLM, "SOFTWARE\\Policies\\Microsoft\\Windows\\System", "UploadUserActivities", 0),
        ],
    ),
    tweak(
        "recall",
        Privacy,
        "Désactiver Recall (captures IA)",
        "Empêche l'enregistrement périodique de captures d'écran analysées par l'IA de Windows.",
        true,
        &[policy(HKCU, "Software\\Policies\\Microsoft\\Windows\\WindowsAI", "DisableAIDataAnalysis", 1)],
    ),
    tweak(
        "copilot",
        Privacy,
        "Désactiver Copilot",
        "Retire Copilot de la barre des tâches et désactive l'assistant intégré.",
        false,
        &[
            policy(HKCU, "Software\\Policies\\Microsoft\\Windows\\WindowsCopilot", "TurnOffWindowsCopilot", 1),
            dword_toggle(HKCU, ADVANCED, "ShowCopilotButton", 0, 1),
        ],
    ),
    tweak(
        "widgets-news",
        Privacy,
        "Désactiver les widgets d'actualités",
        "Supprime le panneau Widgets (actualités, météo, contenus sponsorisés).",
        false,
        &[policy(HKLM, "SOFTWARE\\Policies\\Microsoft\\Dsh", "AllowNewsAndInterests", 0)],
    ),
    // --- Accélérer ----------------------------------------------------------------------------------
    tweak(
        "game-mode",
        SpeedUp,
        "Activer le mode Jeu",
        "Windows priorise l'application au premier plan et suspend les mises à jour pendant les jeux.",
        true,
        &[dword_toggle(HKCU, "Software\\Microsoft\\GameBar", "AutoGameModeEnabled", 1, 0)],
    ),
    tweak(
        "game-dvr-off",
        SpeedUp,
        "Désactiver l'enregistrement en arrière-plan",
        "Coupe Game DVR, qui capture en continu l'écran pendant les jeux et consomme CPU et GPU.",
        true,
        &[
            dword_toggle(HKCU, "System\\GameConfigStore", "GameDVR_Enabled", 0, 1),
            dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", "AppCaptureEnabled", 0, 1),
        ],
    ),
    tweak(
        "menu-delay",
        SpeedUp,
        "Menus plus réactifs",
        "Réduit le délai d'ouverture des sous-menus de 400 ms à 100 ms. Effet à la prochaine session.",
        true,
        &[edit(HKCU, "Control Panel\\Desktop", "MenuShowDelay", Value::Text("100"), Some(Value::Text("400")))],
    ),
    tweak(
        "startup-delay",
        SpeedUp,
        "Démarrage des applications sans délai",
        "Supprime la temporisation que Windows impose aux programmes au démarrage de la session.",
        true,
        &[policy(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize", "StartupDelayInMSec", 0)],
    ),
    with_restart(tweak(
        "visual-effects-performance",
        SpeedUp,
        "Effets visuels : priorité aux performances",
        "Désactive les animations de fenêtres et de barre des tâches. Effet à la prochaine session.",
        false,
        &[
            dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects", "VisualFXSetting", 2, 0),
            edit(HKCU, "Control Panel\\Desktop\\WindowMetrics", "MinAnimate", Value::Text("0"), Some(Value::Text("1"))),
            dword_toggle(HKCU, ADVANCED, "TaskbarAnimations", 0, 1),
        ],
    )),
    tweak(
        "transparency-off",
        SpeedUp,
        "Désactiver la transparence",
        "Supprime les effets de verre de la barre des tâches et de Démarrer (gain sur les petites configurations).",
        false,
        &[dword_toggle(HKCU, PERSONALIZE, "EnableTransparency", 0, 1)],
    ),
    tweak(
        "background-apps-off",
        SpeedUp,
        "Bloquer les applis en arrière-plan",
        "Les applications du Store ne tournent plus en tâche de fond. Certaines notifications peuvent être retardées.",
        false,
        &[dword_toggle(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications", "GlobalUserDisabled", 1, 0)],
    ),
    with_restart(tweak(
        "gpu-scheduling",
        SpeedUp,
        "Planification GPU accélérée",
        "Laisse la carte graphique gérer sa propre mémoire vidéo (cartes récentes). Nécessite un redémarrage.",
        false,
        &[dword_toggle(HKLM, "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "HwSchMode", 2, 1)],
    )),
    // --- Personnaliser ------------------------------------------------------------------------------
    tweak(
        "show-extensions",
        Personalize,
        "Afficher les extensions de fichiers",
        "Affiche « .exe », « .pdf »… dans l'Explorateur : indispensable pour repérer un fichier déguisé.",
        true,
        &[dword_toggle(HKCU, ADVANCED, "HideFileExt", 0, 1)],
    ),
    tweak(
        "show-hidden-files",
        Personalize,
        "Afficher les fichiers cachés",
        "Rend visibles les dossiers comme AppData ou .git dans l'Explorateur.",
        false,
        &[dword_toggle(HKCU, ADVANCED, "Hidden", 1, 2)],
    ),
    tweak(
        "taskbar-end-task",
        Personalize,
        "« Fin de tâche » dans la barre des tâches",
        "Ajoute « Fin de tâche » au clic droit sur une application bloquée.",
        true,
        &[policy(HKCU, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings", "TaskbarEndTask", 1)],
    ),
    TweakDef {
        id: "classic-context-menu",
        pack: Personalize,
        label: "Menu contextuel complet",
        description: "Affiche directement le menu clic droit complet, sans passer par « Afficher plus d'options ». Effet après redémarrage de l'Explorateur.",
        requires_restart: false,
        recommended: false,
        edits: &[edit(HKCU, CLASSIC_MENU_SERVER, "", Value::Text(""), None)],
        key_removed_when_off: Some((HKCU, CLASSIC_MENU_KEY)),
    },
    tweak(
        "taskbar-left",
        Personalize,
        "Barre des tâches alignée à gauche",
        "Replace le bouton Démarrer et les icônes à gauche, comme dans Windows 10.",
        false,
        &[dword_toggle(HKCU, ADVANCED, "TaskbarAl", 0, 1)],
    ),
    tweak(
        "explorer-this-pc",
        Personalize,
        "Explorateur ouvert sur « Ce PC »",
        "L'Explorateur s'ouvre sur vos lecteurs plutôt que sur l'accueil.",
        false,
        &[dword_toggle(HKCU, ADVANCED, "LaunchTo", 1, 2)],
    ),
    tweak(
        "compact-explorer",
        Personalize,
        "Explorateur compact",
        "Réduit l'espacement entre les éléments pour afficher davantage de fichiers.",
        false,
        &[dword_toggle(HKCU, ADVANCED, "UseCompactMode", 1, 0)],
    ),
    tweak(
        "dark-mode",
        Personalize,
        "Mode sombre",
        "Thème sombre pour Windows et les applications.",
        false,
        &[
            dword_toggle(HKCU, PERSONALIZE, "AppsUseLightTheme", 0, 1),
            dword_toggle(HKCU, PERSONALIZE, "SystemUsesLightTheme", 0, 1),
        ],
    ),
    tweak(
        "long-paths",
        Personalize,
        "Chemins longs (plus de 260 caractères)",
        "Lève la limite historique de Windows sur la longueur des chemins — évite des erreurs npm, Gradle ou Git.",
        true,
        &[dword_toggle(HKLM, "SYSTEM\\CurrentControlSet\\Control\\FileSystem", "LongPathsEnabled", 1, 0)],
    ),
    tweak(
        "developer-mode",
        Personalize,
        "Mode développeur",
        "Autorise les liens symboliques sans droits administrateur et l'installation d'applications non signées.",
        false,
        &[dword_toggle(HKLM, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock", "AllowDevelopmentWithoutDevLicense", 1, 0)],
    ),
];

pub fn find(id: &str) -> Option<&'static TweakDef> {
    TWEAKS.iter().find(|tweak| tweak.id == id)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn identifiers_are_unique() {
        let ids: HashSet<&str> = TWEAKS.iter().map(|tweak| tweak.id).collect();
        assert_eq!(ids.len(), TWEAKS.len());
    }

    #[test]
    fn every_tweak_writes_at_least_one_value() {
        assert!(TWEAKS.iter().all(|tweak| !tweak.edits.is_empty()));
    }

    #[test]
    fn hklm_tweaks_require_admin() {
        assert!(find("telemetry").is_some_and(TweakDef::requires_admin));
        assert!(find("show-extensions").is_some_and(|tweak| !tweak.requires_admin()));
    }
}

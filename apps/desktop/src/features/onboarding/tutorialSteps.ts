export interface TutorialStep {
    titleKey: string;
    bodyKey: string;
    icon: string;
}

/** Les 10 étapes demandées (mission V3 §5), plus la boîte à outils « Mon PC » (V4, docs/adr/0017) — mêmes
 * clés i18n dans les 3 dictionnaires (en/fr/es). */
export const TUTORIAL_STEPS: TutorialStep[] = [
    {
        titleKey: "tutorial.stepDashboardTitle",
        bodyKey: "tutorial.stepDashboardBody",
        icon: "dashboard",
    },
    {
        titleKey: "tutorial.stepAddFolderTitle",
        bodyKey: "tutorial.stepAddFolderBody",
        icon: "create_new_folder",
    },
    {
        titleKey: "tutorial.stepStartScanTitle",
        bodyKey: "tutorial.stepStartScanBody",
        icon: "play_arrow",
    },
    {
        titleKey: "tutorial.stepConfidenceTitle",
        bodyKey: "tutorial.stepConfidenceBody",
        icon: "verified",
    },
    {
        titleKey: "tutorial.stepSelectSafeTitle",
        bodyKey: "tutorial.stepSelectSafeBody",
        icon: "check_circle",
    },
    {
        titleKey: "tutorial.stepManualReviewTitle",
        bodyKey: "tutorial.stepManualReviewBody",
        icon: "fact_check",
    },
    { titleKey: "tutorial.stepTrashTitle", bodyKey: "tutorial.stepTrashBody", icon: "delete" },
    { titleKey: "tutorial.stepModesTitle", bodyKey: "tutorial.stepModesBody", icon: "tune" },
    {
        titleKey: "tutorial.stepConfirmationTitle",
        bodyKey: "tutorial.stepConfirmationBody",
        icon: "task_alt",
    },
    { titleKey: "tutorial.stepHistoryTitle", bodyKey: "tutorial.stepHistoryBody", icon: "history" },
    {
        titleKey: "tutorial.stepToolkitTitle",
        bodyKey: "tutorial.stepToolkitBody",
        icon: "health_and_safety",
    },
];

import type { ReactNode } from "react";

import { SideNavBar } from "@/components/layout/SideNavBar";
import { TopNavBar } from "@/components/layout/TopNavBar";
import { OnboardingTutorial } from "@/features/onboarding/OnboardingTutorial";

interface AppShellProps {
    children: ReactNode;
    headerSlot?: ReactNode;
}

export function AppShell({ children, headerSlot }: AppShellProps) {
    return (
        <div className="flex h-screen w-full bg-background">
            <OnboardingTutorial />
            <SideNavBar />
            <div className="relative ml-[240px] flex h-full flex-1 flex-col">
                <TopNavBar>{headerSlot}</TopNavBar>
                <main className="flex-1 overflow-y-auto bg-background p-margin-desktop pt-[calc(4rem+var(--spacing-margin-desktop))]">
                    <div className="mx-auto max-w-container-max space-y-8 pb-12">{children}</div>
                </main>
            </div>
        </div>
    );
}

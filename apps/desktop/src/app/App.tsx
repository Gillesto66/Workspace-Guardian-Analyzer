import { RouterProvider } from "react-router-dom";

import { Providers } from "@/app/providers";
import { router } from "@/app/router";
import { RamWatcher } from "@/features/toolkit/RamWatcher";

export function App() {
    return (
        <Providers>
            <RamWatcher />
            <RouterProvider router={router} />
        </Providers>
    );
}

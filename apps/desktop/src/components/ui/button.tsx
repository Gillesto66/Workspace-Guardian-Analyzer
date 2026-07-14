import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { forwardRef, type ButtonHTMLAttributes } from "react";

import { cn } from "@/lib/utils";

const buttonVariants = cva(
    "inline-flex items-center justify-center gap-2 rounded-md font-body-md text-body-md font-semibold transition-all duration-150 active:scale-[0.98] disabled:pointer-events-none disabled:opacity-50",
    {
        variants: {
            variant: {
                primary:
                    "bg-primary text-on-primary hover:bg-primary/90 shadow-[0_4px_12px_rgba(173,198,255,0.2)]",
                secondary:
                    "border border-outline-variant bg-transparent text-on-surface hover:bg-surface-variant",
                ghost: "text-on-surface-variant hover:bg-surface-variant hover:text-on-surface",
                destructive: "bg-error text-on-error hover:bg-error/90",
            },
            size: {
                compact: "h-8 px-4 text-sm",
                default: "h-10 px-6",
                lg: "h-12 px-8",
            },
        },
        defaultVariants: {
            variant: "primary",
            size: "default",
        },
    },
);

export interface ButtonProps
    extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {
    asChild?: boolean;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
    ({ className, variant, size, asChild = false, ...props }, ref) => {
        const Comp = asChild ? Slot : "button";
        return (
            <Comp
                className={cn(buttonVariants({ variant, size, className }))}
                ref={ref}
                {...props}
            />
        );
    },
);
Button.displayName = "Button";

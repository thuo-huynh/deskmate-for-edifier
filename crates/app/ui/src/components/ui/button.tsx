import { cva, type VariantProps } from "class-variance-authority";
import { clsx, type ClassValue } from "clsx";
import type { ComponentProps } from "react";
import { twMerge } from "tailwind-merge";

export const cn = (...classes: ClassValue[]) => twMerge(clsx(classes));

/** shadcn/ui's Button, in this design's shapes. */
const button = cva("shrink-0 rounded-full font-bold", {
  variants: {
    variant: {
      primary: "min-h-12 bg-accent px-7 text-on-accent",
      outline: "min-h-10 border border-line-2 px-4",
      pill: "min-h-8 px-2.5 text-[13px] bg-card-2 aria-pressed:bg-ink aria-pressed:text-panel",
      chip: "min-h-[30px] border border-line-2 px-3 text-xs aria-pressed:border-accent aria-pressed:text-accent",
      quiet: "min-h-[30px] text-xs text-muted",
      icon: "flex size-9 items-center justify-center text-muted",
    },
  },
  defaultVariants: { variant: "outline" },
});

export function Button({ className, variant, ...props }: ComponentProps<"button"> & VariantProps<typeof button>) {
  return <button type="button" className={cn(button({ variant }), className)} {...props} />;
}

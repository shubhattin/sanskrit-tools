"use client"

import * as React from "react"
import { Dialog as SheetPrimitive } from "@base-ui/react/dialog"
import { cn } from "cn"

import { Button } from "@/components/ui/button"
import { XIcon } from "lucide-react"

function Sheet({ ...props }: SheetPrimitive.Root.Props) {
  return <SheetPrimitive.Root data-slot="sheet" {...props} />
}

function SheetTrigger({ ...props }: SheetPrimitive.Trigger.Props) {
  return <SheetPrimitive.Trigger data-slot="sheet-trigger" {...props} />
}

function SheetClose({ ...props }: SheetPrimitive.Close.Props) {
  return <SheetPrimitive.Close data-slot="sheet-close" {...props} />
}

function SheetPortal({ ...props }: SheetPrimitive.Portal.Props) {
  return <SheetPrimitive.Portal data-slot="sheet-portal" {...props} />
}

function SheetOverlay({ className, ...props }: SheetPrimitive.Backdrop.Props) {
  return (
    <SheetPrimitive.Backdrop
      data-slot="sheet-overlay"
      className={cn(
        "fixed inset-0 z-50 bg-black/40 backdrop-blur-sm transition-opacity duration-200 data-ending-style:opacity-0 data-starting-style:opacity-0 dark:bg-black/60",
        className
      )}
      {...props}
    />
  )
}

type SheetSide = "top" | "right" | "bottom" | "left"

/**
 * Per-side placement. Plain utilities (no `data-[side]` variants), so a `className` such as
 * `sm:max-w-2xl` or `max-w-xs` replaces the default width. `before:` is the luminous edge.
 */
const SIDE: Record<SheetSide, string> = {
  right:
    "inset-y-0 right-0 h-full w-full border-l data-ending-style:translate-x-10 data-starting-style:translate-x-10 sm:max-w-xl before:inset-y-0 before:-left-px before:w-px before:bg-linear-to-b",
  left: "inset-y-0 left-0 h-full w-[88%] max-w-sm border-r data-ending-style:-translate-x-10 data-starting-style:-translate-x-10 before:inset-y-0 before:-right-px before:w-px before:bg-linear-to-b",
  top: "inset-x-0 top-0 h-auto border-b data-ending-style:-translate-y-10 data-starting-style:-translate-y-10 before:inset-x-0 before:-bottom-px before:h-px before:bg-linear-to-r",
  bottom:
    "inset-x-0 bottom-0 h-auto border-t data-ending-style:translate-y-10 data-starting-style:translate-y-10 before:inset-x-0 before:-top-px before:h-px before:bg-linear-to-r",
}

function SheetContent({
  className,
  children,
  side = "right",
  showCloseButton = true,
  headerActions,
  ...props
}: SheetPrimitive.Popup.Props & {
  side?: SheetSide
  showCloseButton?: boolean
  /** Icon buttons shown left of Close (open in a new tab…). */
  headerActions?: React.ReactNode
}) {
  return (
    <SheetPortal>
      <SheetOverlay />
      <SheetPrimitive.Popup
        data-slot="sheet-content"
        data-side={side}
        data-actions={headerActions ? "" : undefined}
        className={cn(
          "group/sheet-content surface-raised fixed z-50 flex flex-col gap-4 text-sm text-popover-foreground outline-none transition duration-250 ease-out data-ending-style:opacity-0 data-starting-style:opacity-0",
          "before:pointer-events-none before:absolute before:z-10 before:from-transparent before:via-primary/60 before:to-transparent",
          // Dimmed while another sheet or dialog is open on top (nested ones have no backdrop).
          "after:pointer-events-none after:absolute after:inset-0 after:z-20 after:bg-black/45 after:opacity-0 after:transition-opacity after:duration-200 data-nested-dialog-open:after:opacity-100",
          SIDE[side],
          className
        )}
        {...props}
      >
        {children}
        {headerActions || showCloseButton ? (
          <div
            data-slot="sheet-actions"
            className="absolute top-3 right-3 z-10 flex items-center gap-0.5"
          >
            {headerActions}
            {showCloseButton && (
              <SheetPrimitive.Close
                data-slot="sheet-close"
                render={<Button variant="ghost" size="icon-sm" />}
              >
                <XIcon />
                <span className="sr-only">Close</span>
              </SheetPrimitive.Close>
            )}
          </div>
        ) : null}
      </SheetPrimitive.Popup>
    </SheetPortal>
  )
}

function SheetHeader({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sheet-header"
      className={cn(
        "flex flex-col gap-0.5 p-4 pr-12 group-data-actions/sheet-content:pr-20",
        className
      )}
      {...props}
    />
  )
}

function SheetFooter({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sheet-footer"
      className={cn("mt-auto flex flex-col gap-2 p-4", className)}
      {...props}
    />
  )
}

function SheetTitle({ className, ...props }: SheetPrimitive.Title.Props) {
  return (
    <SheetPrimitive.Title
      data-slot="sheet-title"
      className={cn(
        "text-base font-semibold text-foreground",
        className
      )}
      {...props}
    />
  )
}

function SheetDescription({
  className,
  ...props
}: SheetPrimitive.Description.Props) {
  return (
    <SheetPrimitive.Description
      data-slot="sheet-description"
      className={cn("text-sm text-muted-foreground", className)}
      {...props}
    />
  )
}

export {
  Sheet,
  SheetTrigger,
  SheetClose,
  SheetContent,
  SheetHeader,
  SheetFooter,
  SheetTitle,
  SheetDescription,
}

// "Support Our Projects": the ways to give to The Sanskrit Channel, as on its other sites (../krida's
// SupportOptions): UPI with its QR code, Razorpay, PayPal, and memberships on Patreon and YouTube.
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger
} from '@/components/ui/dialog';
import { cn } from '@/lib/utils';
import { Contribute, PayPal, Patreon, Razorpay, UPI, Youtube, type BrandIcon } from './brand-icons';

const UPI_ID = 'thesanskritchannel@okicici';
const UPI_LINK = `upi://pay?pa=${UPI_ID}&pn=${encodeURIComponent('The Sanskrit Channel')}&cu=INR`;
const QR_SIZE = 152;

function Brand({ icon, className }: { icon: BrandIcon; className?: string }) {
  return (
    <svg
      aria-hidden
      viewBox={icon.viewBox}
      fill="currentColor"
      className={cn('inline-block shrink-0', className)}
      dangerouslySetInnerHTML={{ __html: icon.c }}
    />
  );
}

/** The UPI link as a QR code, the channel's mark in its middle. */
function UpiQr() {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let cancelled = false;
    // Loaded with the dialog, not with every page.
    void import('qrcode').then(({ default: QRCode }) => {
      if (cancelled || !canvas.current) return;
      // A high error correction level: the mark covers part of the code.
      return QRCode.toCanvas(canvas.current, UPI_LINK, {
        width: QR_SIZE,
        margin: 1.2,
        errorCorrectionLevel: 'H',
        color: { dark: '#000000', light: '#ffffff' }
      });
    });
    return () => {
      cancelled = true;
    };
  }, []);
  return (
    <a
      href={UPI_LINK}
      title="Pay by UPI"
      className="relative block rounded-lg bg-white p-1 shadow-sm ring-1 ring-border"
      style={{ width: QR_SIZE + 8, height: QR_SIZE + 8 }}
    >
      {/* Its final size up front, so the dialog does not move when the code is drawn. */}
      <canvas ref={canvas} width={QR_SIZE} height={QR_SIZE} className="block bg-white" />
      <img
        src="/img/tsc_icon_64.png"
        alt=""
        width={40}
        height={40}
        className="absolute top-1/2 left-1/2 size-10 -translate-1/2 rounded-full bg-white p-1 shadow-md"
      />
    </a>
  );
}

function Way({ href, icon, children }: { href: string; icon: ReactNode; children: ReactNode }) {
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      className="flex items-center justify-center gap-2 rounded-lg px-2 py-1 text-sm text-primary underline-offset-4 transition-colors hover:bg-primary/8 hover:underline"
    >
      {icon}
      {children}
    </a>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h3 className="text-xs font-semibold tracking-wide text-muted-foreground uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}

export function SupportContent() {
  return (
    <div className="flex flex-col gap-5">
      <Section title="One-time contributions">
        <a
          href={UPI_LINK}
          className="flex items-center justify-center gap-1.5 text-sm"
          title="Pay by UPI"
        >
          <Brand icon={UPI} className="size-6" />
          UPI: <span className="font-medium text-primary">{UPI_ID}</span>
        </a>
        <div className="flex justify-center py-1">
          <UpiQr />
        </div>
        <Way
          href="https://pages.razorpay.com/thesanskritchannel"
          icon={<Brand icon={Razorpay} className="h-4 w-[4.6rem] text-[#072654] dark:text-white" />}
        >
          rzp.com/thesanskritchannel
        </Way>
        <Way
          href="https://www.paypal.me/thesanskritchannel"
          icon={<Brand icon={PayPal} className="h-5 w-8" />}
        >
          paypal.me/thesanskritchannel
        </Way>
      </Section>
      <Section title="Monthly memberships">
        <Way
          href="https://www.patreon.com/thesanskritchannel"
          icon={<Brand icon={Patreon} className="size-5 rounded-sm bg-white" />}
        >
          Join on Patreon
        </Way>
        <Way
          href="https://www.youtube.com/channel/UCqFg6QnwgtVHo1iFgpxrx-A/join"
          icon={<Brand icon={Youtube} className="h-4 w-6" />}
        >
          Join on YouTube
        </Way>
      </Section>
    </div>
  );
}

/** The header's button and its dialog. `wide`: with its label, as in the mobile menu. */
export function SupportButton({ wide = false, className }: { wide?: boolean; className?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger
        render={
          <Button
            variant="ghost"
            size={wide ? 'default' : 'sm'}
            className={cn('gap-1.5', className)}
            title="Support our projects"
          />
        }
      >
        <Brand icon={Contribute} className="size-5 text-rose-500 dark:text-rose-300" />
        <span className={cn('text-sm font-semibold', !wide && 'max-lg:hidden')}>Support</span>
      </DialogTrigger>
      <DialogContent className="max-h-[calc(100dvh-2rem)] w-[min(22rem,calc(100vw-2rem))] overflow-y-auto sm:max-w-[22rem]">
        <DialogHeader className="items-center text-center">
          <DialogTitle className="text-lg font-bold text-saffron">Support Our Projects</DialogTitle>
          <DialogDescription className="font-medium text-saffron/90">
            Pay as you wish
          </DialogDescription>
        </DialogHeader>
        <SupportContent />
      </DialogContent>
    </Dialog>
  );
}

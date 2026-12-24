import { toast } from 'sonner';

/** Puts text on the clipboard and says so. */
export async function copy(content: string, what: string) {
  try {
    await navigator.clipboard.writeText(content);
    toast.success(`${what} copied`);
  } catch {
    toast.error('The browser did not allow copying');
  }
}

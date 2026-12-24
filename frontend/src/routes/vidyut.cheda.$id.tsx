import { createFileRoute } from '@tanstack/react-router';

// A saved text; rendered by the parent (`vidyut.cheda.tsx`), which reads the id.
export const Route = createFileRoute('/vidyut/cheda/$id')({ component: () => null });

// The website's glossary of grammatical terms (`frontend/src/lib/grammar-terms.ts`) → the app's
// copy, `desktop/store/src/terms.json`. Run after changing it: bun desktop/scripts/terms.ts
import { GRAMMAR_TERMS } from '../../frontend/src/lib/grammar-terms';

const out = `${import.meta.dir}/../store/src/terms.json`;
await Bun.write(out, `[\n${GRAMMAR_TERMS.map((t) => '  ' + JSON.stringify(t)).join(',\n')}\n]\n`);
console.log(`${GRAMMAR_TERMS.length} terms`);

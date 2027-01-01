#!/usr/bin/env python3
"""Compares the desktop store with the web API on the same database: run the API
(`cargo run --release --bin main` at the repo root), then
`python3 desktop/scripts/parity.py [http://127.0.0.1:5780]`.

The queries are sampled from the data (headwords, inflected forms, misspellings, other scripts)."""
import json, os, random, sqlite3, subprocess, sys, urllib.parse, urllib.request
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
DESKTOP = os.path.dirname(HERE)
DATA = os.environ.get("SANSKRIT_TOOLS_DATA", os.path.join(DESKTOP, "data"))
API = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:5780") + "/api"
random.seed(5)

db = sqlite3.connect(f"file:{urllib.parse.quote(os.path.join(DATA, 'dict.db'))}?mode=ro", uri=True)
ids = [r[0] for r in db.execute("SELECT id FROM entries WHERE id % 1999 = 0")]
heads = [db.execute("SELECT headword FROM entries WHERE id = ?", (i,)).fetchone()[0] for i in random.sample(ids, 120)]
slp = [r[0] for r in db.execute("SELECT key_slp1 FROM entry_keys WHERE entry_id % 7919 = 0 AND length(key_slp1) > 3")]
pids = [random.randrange(1, 380000) for _ in range(160)]
forms = [r[0] for p in pids for r in db.execute("SELECT form_slp1 FROM paradigm_forms WHERE form_slp1 >= (SELECT lemma_slp1 FROM paradigms WHERE id >= ? LIMIT 1) LIMIT 1", (p,))]
def misspell(s):
    i = random.randrange(len(s)); return s[:i] + random.choice("aeikgtnpm") + s[i + 1:]

qs = [("sa", h) for h in heads if len(h) < 60]
qs += [("sa", f) for f in forms] + [("sa", misspell(k)) for k in random.sample(slp, min(80, len(slp)))]
qs += [("sa", q) for q in ["धर्म", "dharma", "krishna", "jnana", "rāmeṇa", "रामो", "वनं", "संचार", "तत्व", "gacchati", "abhavat", "zzzz", "राम गच्छति"]]
qs += [("suggest", h[:random.randint(1, 4)]) for h in heads[:80]]
qs += [("split", t) for t in ["तथैव", "रामश्चैव", "नमस्ते", "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः", "वागर्थाविव सम्पृक्तौ", "कोऽपि", "इत्युक्त्वा", "यद्यपि सूर्योदयः"]]
qs += [("paradigms", q) for q in ["राम", "भू", "गम्", "राजन्", "अस्मद्", "कृ"]]
qs += [("dhatu", str(i)) for i in random.sample([r[0] for r in db.execute("SELECT id FROM dhatus")], 20)]
qs += [("sutra", i) for i in ["1.1.001", "1.1.002", "3.2.123", "6.1.077", "8.4.068"]]

def api(kind, q):
    e = urllib.parse.quote
    url, body = {
        "sa": (f"/search?limit=20&q={e(q)}", None),
        "suggest": (f"/suggest?q={e(q)}", None),
        "paradigms": (f"/paradigms?q={e(q)}", None),
        "dhatu": (f"/dhatus/{e(q)}", None),
        "sutra": (f"/sutras/{e(q)}", None),
        "split": ("/vidyut/sandhi/split", {"text": q}),
    }[kind]
    req = urllib.request.Request(API + url, data=json.dumps(body).encode() if body else None, headers={"content-type": "application/json"})
    return json.load(urllib.request.urlopen(req))

def norm(kind, v, web):
    """Both answers in one shape."""
    if kind == "sa":
        ent = (lambda h: h["id"]) if web else (lambda h: h["entry"]["id"])
        mk = "match" if web else "match_kind"
        return {
            "slp1": v["slp1"], "did_you_mean": v["did_you_mean"], "forms": v["forms"], "vidyut": v["vidyut_forms"],
            "groups": [(g["dictionary"]["slug"], g["total"], [(ent(h), h[mk]) for h in g["entries"]]) for g in v["groups"]],
        }
    if kind == "split":
        if web:
            return [(c["chunk"], c["readings"], [[s["left"], s["right"], s["left_known"], s["right_known"]] for s in c["splits"]]) for c in v]
        return [(c["chunk"], c["readings"], c["splits"]) for c in v]
    if kind == "paradigms":
        return [p["id"] for p in v]
    if kind in ("dhatu", "sutra"):
        works = v.get("works") or v.get("commentaries") or v.get("entries") or []
        return [(w["dictionary"]["slug"], [e["id"] for e in w["entries"]]) for w in works]
    return v

out = subprocess.run(
    ["cargo", "run", "-q", "--release", "-p", "dict-store", "--example", "query"], cwd=DESKTOP, text=True, capture_output=True,
    input="".join(f"{k} {q}\n" for k, q in qs), env={**os.environ, "SANSKRIT_TOOLS_DATA": DATA})
if out.returncode:
    sys.exit(out.stderr)
def rounded(v):
    """f32 shares print with other digits on the two sides."""
    if isinstance(v, float): return round(v, 4)
    if isinstance(v, dict): return {k: rounded(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)): return [rounded(x) for x in v]
    return v

with ThreadPoolExecutor(8) as pool:
    answers = list(pool.map(lambda kq: api(*kq), qs))
bad, seen = {}, {}
for (k, q), line, answer in zip(qs, out.stdout.splitlines(), answers, strict=True):
    seen[k] = seen.get(k, 0) + 1
    ours, web = rounded(norm(k, json.loads(line), False)), rounded(norm(k, answer, True))
    if json.dumps(ours, sort_keys=True) != json.dumps(web, sort_keys=True):
        bad.setdefault(k, []).append(q)
        if len(bad[k]) <= 3:
            if isinstance(web, dict):
                diff = [f for f in web if json.dumps(web[f], sort_keys=True) != json.dumps(ours[f], sort_keys=True)]
                print(f"DIFF {k} {q!r} in {diff}")
                for f in diff: print("   web ", json.dumps(web[f], ensure_ascii=False)[:400]); print("   ours", json.dumps(ours[f], ensure_ascii=False)[:400])
            else:
                print(f"DIFF {k} {q!r}\n   web  {json.dumps(web, ensure_ascii=False)[:400]}\n   ours {json.dumps(ours, ensure_ascii=False)[:400]}")
for k, n in seen.items():
    print(f"{k:<10} {n - len(bad.get(k, []))}/{n} identical")
sys.exit(bool(bad))

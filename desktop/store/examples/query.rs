//! Asks the desktop data from the command line, one JSON answer per line of stdin:
//! `sa <q>`, `en <q>`, `suggest <q>`, `split <text>`, `paradigms <q>`, `dhatu <id>`, `sutra <id>`.
//! `scripts/parity.py` compares the answers with the web API's.

use dict_store::Store;
use std::io::BufRead;

fn main() {
  let s = Store::open_default().unwrap_or_else(|e| panic!("{e}"));
  for line in std::io::stdin().lock().lines().map_while(Result::ok) {
    let (what, q) = line.split_once(' ').unwrap_or((&line, ""));
    let v = match what {
      "sa" | "en" => serde_json::to_value(s.search(q, what == "en", None, 20).unwrap()),
      "suggest" => serde_json::to_value(s.suggest(q, 12).unwrap()),
      "paradigms" => serde_json::to_value(s.paradigms_of(q).unwrap()),
      "dhatu" => serde_json::to_value(s.dhatu(q.parse().unwrap_or(0)).unwrap()),
      "sutra" => serde_json::to_value(s.sutra(q).unwrap()),
      "split" => Ok(match s.sandhi_split(q) {
        Ok(chunks) => chunks
          .iter()
          .map(|c| {
            serde_json::json!({
              "chunk": c.chunk,
              "readings": c.readings,
              "splits": c.splits.iter().map(|s| (&s.left, &s.right, s.left_known, s.right_known)).collect::<Vec<_>>(),
            })
          })
          .collect(),
        Err(e) => serde_json::json!({ "error": e }),
      }),
      _ => Ok(serde_json::Value::Null),
    };
    println!("{}", v.unwrap());
  }
}

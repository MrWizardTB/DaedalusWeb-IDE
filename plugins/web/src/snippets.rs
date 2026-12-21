//! Short words that Tab makes into code.

use crate::emmet;

const SCRIPT: &[(&str, &str)] = &[
    ("log", "console.log(|);"),
    ("err", "console.error(|);"),
    ("imp", "import { | } from \"\";"),
    ("imd", "import | from \"\";"),
    ("exp", "export { | };"),
    ("fn", "function |() {\n\t\n}"),
    ("afn", "async function |() {\n\t\n}"),
    ("arrow", "const | = () => {\n\t\n};"),
    ("iff", "if (|) {\n\t\n}"),
    ("ife", "if (|) {\n\t\n} else {\n\t\n}"),
    ("fori", "for (let i = 0; i < |.length; i += 1) {\n\t\n}"),
    ("forof", "for (const item of |) {\n\t\n}"),
    ("tryc", "try {\n\t|\n} catch (error) {\n\tconsole.error(error);\n}"),
    ("prom", "new Promise((resolve, reject) => {\n\t|\n});"),
    (
        "fetchj",
        "const response = await fetch(\"|\");\nconst data = await response.json();",
    ),
    ("desc", "describe(\"|\", () => {\n\t\n});"),
    ("test", "test(\"|\", () => {\n\t\n});"),
];

const REACT: &[(&str, &str)] = &[
    ("rfc", "export function |() {\n\treturn (\n\t\t<div></div>\n\t);\n}"),
    ("us", "const [|, set] = useState();"),
    ("ue", "useEffect(() => {\n\t|\n}, []);"),
    ("um", "const | = useMemo(() => , []);"),
    ("ucb", "const | = useCallback(() => {\n\t\n}, []);"),
    ("ur", "const | = useRef(null);"),
];

/// Only a word that begins its line, so names in code stay names.
fn find(line: &str, all: &[&[(&str, &str)]]) -> Option<(usize, String)> {
    let word = line.trim_start();
    all.iter()
        .flat_map(|l| l.iter())
        .find(|s| s.0 == word)
        .map(|s| (word.len(), s.1.to_string()))
}

pub fn script(line: &str) -> Option<(usize, String)> {
    find(line, &[SCRIPT])
}

pub fn react(line: &str) -> Option<(usize, String)> {
    find(line, &[SCRIPT, REACT]).or_else(|| emmet::jsx(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_words_become_code() {
        assert_eq!(script("  log"), Some((3, "console.log(|);".into())));
        assert_eq!(script("a.log"), None);
        assert!(react("us").is_some_and(|s| s.1.contains("useState")));
        assert!(react("p").is_some(), "tags still work");
        for (n, t) in SCRIPT.iter().chain(REACT) {
            assert_eq!(t.matches('|').count(), 1, "{n} says where the caret goes");
        }
    }
}

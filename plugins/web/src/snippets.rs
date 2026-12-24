//! Live templates: short words that Tab makes into code (Settings › Editor › Live
//! Templates). `$NAME$` is a place to fill in, `$NAME:text$` one that shows `text`,
//! `$END$` where the caret goes last.

use daedalus_ui::platform::ext::LiveTemplate;

const SCRIPTS: &[&str] = &["javascript", "javascriptreact", "typescript", "typescriptreact"];
const JSX: &[&str] = &["javascriptreact", "typescriptreact"];

const SCRIPT: &[(&str, &str, &str)] = &[
    ("log", "console.log()", "console.log($END$);"),
    ("err", "console.error()", "console.error($END$);"),
    (
        "imp",
        "import { … } from \"…\"",
        "import { $NAMES$ } from \"$MODULE$\";$END$",
    ),
    ("imd", "import … from \"…\"", "import $NAME$ from \"$MODULE$\";$END$"),
    ("exp", "export { … }", "export { $NAMES$ };$END$"),
    ("fn", "function", "function $NAME$($PARAMETERS$) {\n\t$END$\n}"),
    (
        "afn",
        "async function",
        "async function $NAME$($PARAMETERS$) {\n\t$END$\n}",
    ),
    (
        "arrow",
        "const … = () => {}",
        "const $NAME$ = ($PARAMETERS$) => {\n\t$END$\n};",
    ),
    ("iff", "if", "if ($CONDITION$) {\n\t$END$\n}"),
    ("ife", "if … else", "if ($CONDITION$) {\n\t$END$\n} else {\n\t\n}"),
    (
        "fori",
        "for with an index",
        "for (let $I:i$ = 0; $I$ < $LIST:items$.length; $I$ += 1) {\n\t$END$\n}",
    ),
    (
        "forof",
        "for … of",
        "for (const $ITEM:item$ of $LIST:items$) {\n\t$END$\n}",
    ),
    (
        "tryc",
        "try … catch",
        "try {\n\t$END$\n} catch (error) {\n\tconsole.error(error);\n}",
    ),
    (
        "prom",
        "new Promise",
        "new Promise((resolve, reject) => {\n\t$END$\n});",
    ),
    (
        "fetchj",
        "fetch JSON",
        "const response = await fetch(\"$URL$\");\nconst $DATA:data$ = await response.json();$END$",
    ),
    ("desc", "describe(\"…\")", "describe(\"$NAME$\", () => {\n\t$END$\n});"),
    ("test", "test(\"…\")", "test(\"$NAME$\", () => {\n\t$END$\n});"),
];

const REACT: &[(&str, &str, &str)] = &[
    (
        "rfc",
        "React function component",
        "export function $NAME:Component$() {\n\treturn (\n\t\t<div>$END$</div>\n\t);\n}",
    ),
    (
        "us",
        "useState",
        "const [$VALUE:value$, $SETTER:setValue$] = useState($INITIAL$);$END$",
    ),
    ("ue", "useEffect", "useEffect(() => {\n\t$END$\n}, [$DEPENDENCIES$]);"),
    (
        "um",
        "useMemo",
        "const $NAME$ = useMemo(() => $VALUE$, [$DEPENDENCIES$]);$END$",
    ),
    (
        "ucb",
        "useCallback",
        "const $NAME$ = useCallback(($PARAMETERS$) => {\n\t$END$\n}, [$DEPENDENCIES$]);",
    ),
    ("ur", "useRef", "const $NAME$ = useRef($INITIAL:null$);$END$"),
];

pub fn templates() -> Vec<LiveTemplate> {
    let make = |group: &str, languages: &[&str], list: &[(&str, &str, &str)]| {
        list.iter()
            .map(|(abbr, description, text)| LiveTemplate {
                group: group.into(),
                abbr: (*abbr).into(),
                description: (*description).into(),
                text: (*text).into(),
                languages: languages.iter().map(|l| (*l).to_string()).collect(),
            })
            .collect::<Vec<_>>()
    };
    let mut all = make("JavaScript", SCRIPTS, SCRIPT);
    all.extend(make("React", JSX, REACT));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_has_its_end_and_reads_well_when_skipped() {
        for t in templates() {
            let (text, places, end) = t.expand();
            assert!(end.is_some(), "{} says where the caret goes", t.abbr);
            assert!(!text.contains('$'), "{}: {text}", t.abbr);
            for p in &places {
                let shown: Vec<String> = p
                    .iter()
                    .map(|r| text.chars().skip(r.start).take(r.len()).collect())
                    .collect();
                assert!(
                    shown.windows(2).all(|w| w[0] == w[1]),
                    "{}: a name shows the same",
                    t.abbr
                );
            }
        }
        let fori = templates().into_iter().find(|t| t.abbr == "fori").expect("fori");
        assert_eq!(fori.expand().0, "for (let i = 0; i < items.length; i += 1) {\n\t\n}");
    }
}

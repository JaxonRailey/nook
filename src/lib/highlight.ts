/** Tiny dependency-free syntax highlighter. Returns HTML (input is escaped); styles live in app.css (.t-*). */

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

const C_LIKE = "if else for while do switch case break continue return new delete typeof instanceof in of try catch finally throw class extends super this static public private protected const let var void null true false async await yield import export from as default";
const KEYWORDS: Record<string, string> = {
  js: `${C_LIKE} function undefined NaN Infinity interface type enum implements readonly abstract namespace declare keyof`,
  python: "import from as def class return if elif else for while in not and or is with try except finally raise pass break continue lambda yield global nonlocal assert del async await True False None self print",
  bash: "if then elif else fi for while until do done case esac in function return exit export local source echo cd curl sudo set unset alias read test",
  json: "true false null",
  c: `${C_LIKE} int long short char float double unsigned signed struct union enum typedef sizeof auto register extern volatile inline bool string namespace using template typename virtual override nullptr include define`,
  rust: "fn let mut const static struct enum impl trait pub use mod crate self Self super match if else for while loop break continue return as in where move ref async await dyn type unsafe true false Some None Ok Err",
  go: "func var const type struct interface map chan package import return if else for range switch case default break continue go defer select fallthrough goto nil true false",
  java: `${C_LIKE} int long short byte char float double boolean String final abstract interface implements package synchronized native throws enum record var`,
  php: "function class extends implements public private protected static const return if else elseif foreach for while switch case break continue new echo use namespace try catch finally throw null true false array fn match",
  sql: "select from where and or not insert into values update set delete create table alter drop index join left right inner outer on group by order having limit offset as distinct union null is in like between exists case when then else end primary key foreign references default",
  css: "important",
  html: "",
  generic: C_LIKE,
};

const ALIASES: Record<string, string> = {
  javascript: "js", jsx: "js", ts: "js", tsx: "js", typescript: "js", mjs: "js", node: "js",
  py: "python", python3: "python",
  sh: "bash", shell: "bash", zsh: "bash", console: "bash", powershell: "bash", ps1: "bash", bat: "bash", cmd: "bash",
  jsonc: "json",
  cpp: "c", "c++": "c", cc: "c", h: "c", hpp: "c", cs: "c", csharp: "c", kotlin: "c", swift: "c", dart: "c", objc: "c", glsl: "c",
  rs: "rust", golang: "go", kt: "c",
  mysql: "sql", postgres: "sql", postgresql: "sql", sqlite: "sql",
  scss: "css", less: "css", xml: "html", svelte: "html", vue: "html",
  yaml: "bash", yml: "bash", toml: "bash", ini: "bash", ruby: "bash", rb: "bash", r: "bash", perl: "bash",
};

const PLAIN = new Set(["text", "txt", "plain", "plaintext", "output", "log", "diff", "markdown", "md", "csv"]);

const LINE_COMMENT: Record<string, string | undefined> = {
  js: "//", c: "//", rust: "//", go: "//", java: "//", php: "//", generic: "//",
  python: "#", bash: "#", sql: "--",
};
const BLOCK_COMMENT = new Set(["js", "c", "rust", "go", "java", "php", "css", "sql", "generic"]);

const cache = new Map<string, RegExp>();

function matcher(lang: string): RegExp {
  let re = cache.get(lang);
  if (re) return re;
  const parts: string[] = [];
  // Groups, in order: 1 comment, 2 string, 3 number, 4 flag, 5 word, 6 call paren.
  const comments: string[] = [];
  if (BLOCK_COMMENT.has(lang)) comments.push(String.raw`/\*[\s\S]*?(?:\*/|$)`);
  if (lang === "html") comments.push(String.raw`<!--[\s\S]*?(?:-->|$)`);
  const line = LINE_COMMENT[lang];
  if (line) comments.push(line.replace(/[-/\\^$*+?.()|[\]{}]/g, "\\$&") + String.raw`[^\n]*`);
  parts.push(`(${comments.length ? comments.join("|") : "(?!)"})`);
  const strings = [
    String.raw`"""[\s\S]*?(?:"""|$)`,
    String.raw`'''[\s\S]*?(?:'''|$)`,
    String.raw`"(?:\\[\s\S]|[^"\\\n])*(?:"|$|(?=\n))`,
    String.raw`'(?:\\[\s\S]|[^'\\\n])*(?:'|$|(?=\n))`,
    "`(?:\\\\[\\s\\S]|[^`\\\\])*(?:`|$)",
  ];
  parts.push(`(${strings.join("|")})`);
  parts.push(String.raw`(\b(?:0x[\da-fA-F]+|\d+(?:\.\d+)?(?:e[+-]?\d+)?)\b)`);
  parts.push(lang === "bash" ? String.raw`((?<![\w-])--?[a-zA-Z][\w-]*)` : "((?!))");
  parts.push(String.raw`([A-Za-z_$][\w$]*)(\s*\()?`);
  re = new RegExp(parts.join("|"), "g");
  cache.set(lang, re);
  return re;
}

export function resolveLang(lang: string | undefined): string | null {
  const name = (lang ?? "").trim().toLowerCase().split(/[\s{,:]/)[0];
  if (PLAIN.has(name)) return null;
  const key = ALIASES[name] ?? name;
  return key in KEYWORDS ? key : "generic";
}

export function highlight(code: string, lang?: string): string {
  const key = resolveLang(lang);
  if (key === null) return esc(code);
  // Very large blocks are left alone to keep streaming responsive.
  if (code.length > 60_000) return esc(code);
  const words = new Set(KEYWORDS[key].split(" "));
  const ci = key === "sql";
  let out = "";
  let last = 0;
  for (const m of code.matchAll(matcher(key))) {
    const at = m.index ?? 0;
    const [all, com, str, num, flag, word, call] = m;
    out += esc(code.slice(last, at));
    last = at + all.length;
    if (com) out += `<i class="t-c">${esc(all)}</i>`;
    else if (str) {
      const isKey = key === "json" && /^\s*:/.test(code.slice(last, last + 8));
      out += `<i class="${isKey ? "t-f" : "t-s"}">${esc(all)}</i>`;
    } else if (num) out += `<i class="t-n">${all}</i>`;
    else if (flag) out += `<i class="t-o">${esc(all)}</i>`;
    else if (word && words.has(ci ? word.toLowerCase() : word)) out += `<i class="t-k">${word}</i>${esc(call ?? "")}`;
    else if (word && call) out += `<i class="t-f">${word}</i>${esc(call)}`;
    else out += esc(all);
  }
  return out + esc(code.slice(last));
}

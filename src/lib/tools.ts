import { call } from "./api";

// Tools the model can call (OpenAI "function" format). "local" ones need no network;
// "web" ones are offered only when web search is switched on.

export interface ToolDef {
  type: "function";
  function: { name: string; description: string; parameters: unknown };
}

const str = (description: string) => ({ type: "string", description });
const def = (name: string, description: string, properties: Record<string, unknown>): ToolDef => ({
  type: "function",
  function: { name, description, parameters: { type: "object", properties, required: Object.keys(properties) } },
});

const LOCAL: ToolDef[] = [
  def("get_datetime", "Returns the current local date, time and time zone of the user.", {}),
  def("calculate", "Evaluates an arithmetic expression, e.g. (12.5 * 3) / 4 + 2 ** 3. Supports + - * / % ** and parentheses.", {
    expression: str("The expression to evaluate"),
  }),
];

const WEB: ToolDef[] = [
  def("web_search", "Searches the web and returns titles, URLs and snippets. Use it for recent or unknown facts.", {
    query: str("The search query"),
  }),
  def("web_fetch", "Downloads a web page and returns its readable text. Use it on a URL from web_search.", {
    url: str("The full http(s) URL"),
  }),
];

export function toolDefs(tools: boolean, web: boolean): ToolDef[] {
  return [...(tools ? LOCAL : []), ...(web ? WEB : [])];
}

function calculate(expr: string): string {
  // Only digits, operators, parentheses and dots can reach the evaluator.
  if (!/^[\d\s+\-*/%().eE]*$/.test(expr) || !expr.trim()) throw new Error("invalid expression");
  const value = Function(`"use strict"; return (${expr});`)();
  if (typeof value !== "number" || !Number.isFinite(value)) throw new Error("not a finite number");
  return String(value);
}

/** Runs one tool call. Errors are returned as text so the model can react to them. */
export async function runTool(name: string, args: Record<string, unknown>): Promise<string> {
  try {
    switch (name) {
      case "get_datetime":
        return new Date().toLocaleString(undefined, { dateStyle: "full", timeStyle: "long" });
      case "calculate":
        return calculate(String(args.expression ?? ""));
      case "web_search": {
        const hits = await call<{ title: string; url: string; snippet: string }[]>("web_search", { query: String(args.query ?? "") });
        return hits.length ? hits.map((h, i) => `${i + 1}. ${h.title}\n${h.url}\n${h.snippet}`).join("\n\n") : "No results.";
      }
      case "web_fetch":
        return await call<string>("web_fetch", { url: String(args.url ?? "") });
      default:
        return `Error: unknown tool ${name}`;
    }
  } catch (e) {
    return `Error: ${e instanceof Error ? e.message : String(e)}`;
  }
}

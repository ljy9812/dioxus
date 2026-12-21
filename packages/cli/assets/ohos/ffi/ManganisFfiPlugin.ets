// Wire protocol for ohos.ffi:
// - requests carry type "std.string" whose value is a JSON array of strings;
//   scalar arguments use plain text, String/&str arguments are verbatim,
//   Option<String> arguments are JSON string literals, and None is "null".
// - the provider returns a single wire string for the `<plugin>.<method>` action.
// - providers signal failures by throwing an Error, which is forwarded to Rust.
import {
  AsyncPluginBase,
  BridgeCallContext,
  BridgeContextRequirement,
  BridgeTypedValue,
} from "@ohos-rs/ability";
import { invokeFfiProvider } from "./ffi_registry";

export class ManganisFfiPlugin extends AsyncPluginBase {
  readonly id = "ohos.ffi";
  readonly requires: BridgeContextRequirement[] = ["ability"];

  async invokeAsync(
    action: string,
    request: BridgeTypedValue,
    _context: BridgeCallContext,
  ): Promise<BridgeTypedValue> {
    if (request.typeName !== "std.string") {
      throw new Error(`Invalid ohos.ffi request type '${request.typeName}': expected 'std.string'`);
    }
    const dot = action.indexOf(".");
    if (dot <= 0 || dot === action.length - 1) {
      throw new Error(`Invalid ohos.ffi action '${action}': expected '<plugin>.<method>'`);
    }
    const plugin = action.substring(0, dot);
    const method = action.substring(dot + 1);
    const args: string[] = [];
    try {
      const parsed = JSON.parse(request.value as string) as string[];
      if (!Array.isArray(parsed)) {
        throw new Error("expected JSON string array");
      }
      for (let i = 0; i < parsed.length; i++) {
        const arg = parsed[i];
        if (typeof arg !== "string") {
          throw new Error("expected string element");
        }
        args.push(arg);
      }
    } catch (_err) {
      throw new Error("Invalid ohos.ffi arguments: expected JSON string array");
    }
    const result = invokeFfiProvider(plugin, method, args);
    return { typeName: "std.string", value: result };
  }
}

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
    const result = invokeFfiProvider(plugin, method, [request.value as string]);
    return { typeName: "std.string", value: result };
  }
}

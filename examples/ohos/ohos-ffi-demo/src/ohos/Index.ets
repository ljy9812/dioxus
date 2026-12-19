import { FfiPluginProvider } from "../../ffi/ffi_registry";

const createEcho: FfiPluginProvider = {
    invoke(method: string, args: string[]): string {
        if (method === "echo") return `echo:${args[0]}`;
        throw new Error(`Unsupported echo method '${method}'`);
    },
};

export default () => createEcho;

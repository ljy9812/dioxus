export interface FfiPluginProvider {
  invoke(method: string, args: string[]): string;
}

const providers: Map<string, FfiPluginProvider> = new Map();

export function registerFfiProvider(plugin: string, provider: FfiPluginProvider): void {
  if (providers.has(plugin)) {
    throw new Error(`Duplicate ohos.ffi provider for plugin '${plugin}'`);
  }
  providers.set(plugin, provider);
}

export function invokeFfiProvider(plugin: string, method: string, args: string[]): string {
  const provider = providers.get(plugin);
  if (provider === undefined) {
    throw new Error(`No ohos.ffi provider registered for plugin '${plugin}'`);
  }
  return provider.invoke(method, args);
}

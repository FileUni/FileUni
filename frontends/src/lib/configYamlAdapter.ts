import { parse, stringify } from "yaml";

export interface ConfigAdapter {
  parse: (source: string) => unknown;
  stringify: (value: unknown) => string;
}

export const configYamlAdapter: ConfigAdapter = {
  parse: (source: string) => {
    const parsed = parse(source) as unknown;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      return {};
    }
    return parsed;
  },
  stringify: (value: unknown) => stringify(value),
};

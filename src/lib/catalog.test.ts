import { describe, expect, it } from "vitest";
import { isInstalled, isUnreviewed, parseExtensions, parseModels, size } from "./catalog";
import { backend, parseSettings, serveArguments, target } from "./settings";

describe("catalog", () => {
  it("reads the model report after other output", () => {
    const [model] = parseModels(
      'Trying to pull…\n{"models":[{"id":"qwen","status":"update available","downloadable":true,"defaultBytes":37000000000}]}\n',
    );
    expect(model).toMatchObject({ id: "qwen", downloadable: true, license: "" });
    expect(isInstalled(model)).toBe(true);
    expect(size(model.bytes)).toBe("37.0 GB");
  });

  it("reads extensions and rejects anything else", () => {
    expect(parseExtensions('{"extensions":[{"name":"lfm3","builtin":false}]}')[0].name).toBe("lfm3");
    expect(() => parseModels("Error: no")).toThrow();
    expect(() => parseModels('{"extensions":[]}')).toThrow();
  });

  it("tells reviewed names from other sources", () => {
    expect(isUnreviewed("lfm3@0.4.0")).toBe(false);
    expect(isUnreviewed("./mine")).toBe(true);
    expect(isUnreviewed("https://github.com/o/x@abc")).toBe(true);
  });
});

describe("settings", () => {
  it("keeps both engines configured", () => {
    const settings = parseSettings('{"engines":{"gufo":{"modelsDir":"/m"}}}');
    expect(backend(settings, "gufo")).toMatchObject({ program: "gufo", modelsDir: "/m" });
    expect(backend(settings, "strix")).toMatchObject({ modelsDir: "" });
  });

  it("has nothing to manage through a URL", () => {
    const settings = parseSettings('{"connection":{"mode":"url"}}');
    expect(target(settings)).toBeNull();
  });

  it("turns the server fields into options", () => {
    const { servers } = parseSettings('{"server":{"context":"64k","sessions":2,"extraArgs":"--npu"}}');
    expect(serveArguments("llm", servers.llm)).toBe("--context 64k --sessions 2 --npu");
  });
});

import { describe, expect, it } from "vitest";
import { formatAddress, parseAddress } from "./address";

describe("server address", () => {
  it("reads what people type after ssh", () => {
    expect(parseAddress(" root@203.0.113.10 ")).toEqual({ user: "root", host: "203.0.113.10", port: 22 });
    expect(parseAddress("deploy@vds.example.com:2222")).toEqual({ user: "deploy", host: "vds.example.com", port: 2222 });
    expect(formatAddress({ user: "deploy", host: "vds.example.com", port: 2222 })).toBe("deploy@vds.example.com:2222");
    expect(formatAddress({ user: "root", host: "h", port: 22 })).toBe("root@h");
  });

  it("refuses anything that could become an ssh option or another host", () => {
    for (const bad of ["vds.example", "@vds.example", "root@-oProxyCommand=calc", "root@vds.example:0", "root@vds.example:70000", "-x@vds", "root@vds example", "root@[::1]:22", "a@b@"]) {
      expect(parseAddress(bad), bad).toBeUndefined();
    }
  });
});

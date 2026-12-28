// Pure reducer tests for the updater state machine (no invoke calls).
import { describe, expect, it } from "vitest";
import { initialUpdateState, updateReducer } from "./updater";

describe("updateReducer", () => {
  it("starts idle", () => {
    expect(initialUpdateState).toEqual({ status: "idle" });
  });

  it("check/checking -> checking", () => {
    expect(updateReducer(initialUpdateState, { type: "check" })).toEqual({
      status: "checking",
    });
    expect(updateReducer(initialUpdateState, { type: "checking" })).toEqual({
      status: "checking",
    });
  });

  it("available carries version + notes", () => {
    expect(
      updateReducer({ status: "checking" }, { type: "available", version: "1.2.0", notes: "fixes" }),
    ).toEqual({ status: "available", version: "1.2.0", notes: "fixes" });
  });

  it("available defaults notes to null", () => {
    expect(updateReducer({ status: "checking" }, { type: "available", version: "2.0.0" })).toEqual({
      status: "available",
      version: "2.0.0",
      notes: null,
    });
  });

  it("up-to-date", () => {
    expect(updateReducer({ status: "checking" }, { type: "up-to-date" })).toEqual({
      status: "up-to-date",
    });
  });

  it("error carries the message", () => {
    expect(updateReducer({ status: "checking" }, { type: "error", message: "net down" })).toEqual({
      status: "error",
      message: "net down",
    });
  });

  it("downloaded carries the version (empty fallback)", () => {
    expect(
      updateReducer({ status: "available", version: "1.2.0", notes: null }, { type: "downloading" }),
    ).toEqual({ status: "downloading" });
    expect(updateReducer({ status: "downloading" }, { type: "downloaded", version: "1.2.0" })).toEqual(
      { status: "downloaded", version: "1.2.0" },
    );
    expect(updateReducer({ status: "downloading" }, { type: "downloaded" })).toEqual({
      status: "downloaded",
      version: "",
    });
  });

  it("a fresh check resets terminal states to checking", () => {
    expect(updateReducer({ status: "error", message: "x" }, { type: "check" })).toEqual({
      status: "checking",
    });
    expect(updateReducer({ status: "up-to-date" }, { type: "checking" })).toEqual({
      status: "checking",
    });
  });
});

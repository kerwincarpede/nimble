import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { clearMocks } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach } from "vitest";
import { rememberKeyLabels, rememberRecordedKeys } from "../app/keys";
import { resetSettings } from "../runtime/settingStore";
import { pinLocale, resetLocale } from "./locale";

pinLocale();

afterEach(() => {
  cleanup();
  clearMocks();
  resetLocale();
  rememberKeyLabels({});
  rememberRecordedKeys({});
});

beforeEach(() => resetSettings());

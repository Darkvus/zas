import { listen } from "@tauri-apps/api/event";
import { type KeyboardEvent, useCallback, useEffect, useState } from "react";
import { api, type Settings as Values, type Status } from "./api";
import { type Locale, type Message, t, toMessage } from "./i18n";
import { shortcutFromEvent } from "./shortcut";
import { applyTheme } from "./theme";

interface KeysProps {
  locale: Locale;
  id: string;
  value: string;
  /** Allows an empty shortcut, which turns the feature off. */
  optional?: boolean;
  onPick: (shortcut: string) => void;
}

/** A shortcut shown as text; click it, then press the keys to change it. */
function Keys({ locale, id, value, optional, onPick }: KeysProps) {
  const [recording, setRecording] = useState(false);
  const press = (event: KeyboardEvent) => {
    if (!recording) return;
    event.preventDefault();
    if (event.key === "Escape") return setRecording(false);
    const shortcut = shortcutFromEvent(event.nativeEvent);
    if (shortcut) {
      setRecording(false);
      onPick(shortcut);
    }
  };
  // Windows often tells a web page only that PrintScreen was let go.
  const release = (event: KeyboardEvent) => {
    if (event.code === "PrintScreen") press(event);
  };
  return (
    <div className="row">
      <button
        id={id}
        type="button"
        className={`keys ${recording ? "recording" : ""}`}
        title={t(locale, "settings.record")}
        onClick={() => setRecording(true)}
        onBlur={() => setRecording(false)}
        onKeyDown={press}
        onKeyUp={release}
      >
        {recording
          ? t(locale, "settings.recording")
          : value || t(locale, "settings.disabled")}
      </button>
      {optional && value && (
        <button type="button" onClick={() => onPick("")}>
          {t(locale, "settings.off")}
        </button>
      )}
    </div>
  );
}

export function Settings() {
  const [values, setValues] = useState<Values | null>(null);
  const [locale, setLocale] = useState<Locale>("en");
  const [error, setError] = useState<Message | null>(null);

  const showStatus = useCallback((status: Status) => {
    setLocale(status.locale);
    applyTheme(status.theme);
  }, []);
  const report = useCallback((reason: unknown) => setError(toMessage(reason)), []);
  const load = useCallback(() => {
    api.settings().then(setValues, report);
    api.status().then(showStatus, report);
  }, [report, showStatus]);

  useEffect(() => {
    load();
    const listener = listen("settings-changed", load);
    return () => {
      listener.then((stop) => stop(), report);
    };
  }, [load, report]);

  useEffect(() => {
    document.documentElement.lang = locale;
    document.title = t(locale, "settings.title");
  }, [locale]);

  /** Runs a change; the answer is the settings as they are now. */
  const change = (apply: Promise<Values>) => {
    setError(null);
    apply.then((now) => {
      setValues(now);
      api.status().then(showStatus, report);
    }, report);
  };

  if (!values) return null;
  return (
    <main className="settings">
      <h1>{t(locale, "settings.title")}</h1>
      {(error ?? values.problem) && (
        <p className="error" role="alert">
          {(() => {
            const shown = error ?? values.problem;
            return shown ? t(locale, shown.key, shown.params) : null;
          })()}
        </p>
      )}

      <div className="field">
        <label htmlFor="hotkey">{t(locale, "settings.hotkey")}</label>
        <Keys
          locale={locale}
          id="hotkey"
          value={values.hotkey}
          onPick={(shortcut) => change(api.setHotkey(shortcut).then(() => api.settings()))}
        />
        <div className="row">
          <button
            type="button"
            onClick={() => change(api.setHotkey("Win+Space").then(() => api.settings()))}
          >
            {t(locale, "settings.winSpace")}
          </button>
        </div>
        <p className="help">{t(locale, "settings.hotkeyHelp")}</p>
      </div>

      <div className="field">
        <label htmlFor="capture">{t(locale, "settings.capture")}</label>
        <Keys
          locale={locale}
          id="capture"
          value={values.captureHotkey}
          optional
          onPick={(shortcut) => change(api.setCaptureHotkey(shortcut))}
        />
        {values.captureHotkey !== "PrintScreen" && (
          <div className="row">
            <button type="button" onClick={() => change(api.setCaptureHotkey("PrintScreen"))}>
              {t(locale, "settings.captureReset")}
            </button>
          </div>
        )}
        <p className="help">{t(locale, "settings.captureHelp")}</p>
        <button type="button" onClick={() => api.openKeyboardSettings().catch(() => undefined)}>
          {t(locale, "settings.captureWindows")}
        </button>
      </div>

      <div className="field">
        <label htmlFor="language">{t(locale, "settings.language")}</label>
        <div className="row">
          <select
            id="language"
            value={values.language}
            onChange={(event) => change(api.setLanguage(event.target.value))}
          >
            <option value="system">{t(locale, "tray.languageSystem")}</option>
            <option value="en">English</option>
            <option value="es">Español</option>
          </select>
        </div>
      </div>

      <label className="check">
        <input
          type="checkbox"
          checked={values.autostart}
          onChange={(event) => change(api.setAutostart(event.target.checked))}
        />
        {t(locale, "settings.autostart")}
      </label>

      <label className="check">
        <input
          type="checkbox"
          checked={values.checkUpdates}
          onChange={(event) => change(api.setCheckUpdates(event.target.checked))}
        />
        {t(locale, "settings.checkUpdates")}
      </label>
      <p className="help">{t(locale, "settings.checkUpdatesHelp")}</p>

      <label className="check">
        <input
          type="checkbox"
          checked={values.currencyRates}
          onChange={(event) => change(api.setCurrencyRates(event.target.checked))}
        />
        {t(locale, "settings.currencyRates")}
      </label>
      <p className="help">{t(locale, "settings.currencyRatesHelp")}</p>

      <div className="field">
        <label htmlFor="theme">{t(locale, "settings.theme")}</label>
        <div className="row">
          <select
            id="theme"
            value={values.theme.theme}
            onChange={(event) => change(api.setTheme(event.target.value))}
          >
            <option value="system">{t(locale, "settings.themeSystem")}</option>
            <option value="light">{t(locale, "settings.themeLight")}</option>
            <option value="dark">{t(locale, "settings.themeDark")}</option>
          </select>
        </div>
      </div>

      <div className="field">
        <label htmlFor="accent">{t(locale, "settings.accent")}</label>
        <div className="row">
          <input
            id="accent"
            type="color"
            value={values.theme.accent ?? "#5b4cdb"}
            onChange={(event) => change(api.setAccent(event.target.value))}
          />
          {values.accentText && (
            <button type="button" onClick={() => change(api.setAccent(""))}>
              {t(locale, "settings.accentReset")}
            </button>
          )}
        </div>
      </div>

      <div className="field">
        <label htmlFor="backdrop">{t(locale, "settings.backdrop")}</label>
        <div className="row">
          <select
            id="backdrop"
            value={values.theme.backdrop}
            onChange={(event) => change(api.setBackdrop(event.target.value))}
          >
            <option value="solid">{t(locale, "settings.backdropSolid")}</option>
            <option value="mica">{t(locale, "settings.backdropMica")}</option>
            <option value="acrylic">{t(locale, "settings.backdropAcrylic")}</option>
          </select>
        </div>
        <p className="help">{t(locale, "settings.backdropHelp")}</p>
      </div>

      <div className="field">
        <label htmlFor="editor">{t(locale, "settings.commands")}</label>
        <div className="row">
          <select
            id="editor"
            value={values.editor}
            onChange={(event) => change(api.setEditor(event.target.value))}
          >
            <option value="auto">
              {t(locale, "settings.editorAuto", { name: values.editors[0]?.name ?? "" })}
            </option>
            {values.editors.map((editor) => (
              <option key={editor.id} value={editor.id}>
                {editor.name}
              </option>
            ))}
          </select>
          <button type="button" onClick={() => api.editCommands().catch(report)}>
            {t(locale, "settings.edit")}
          </button>
        </div>
        <div className="row">
          <button type="button" onClick={() => api.openCommandsFolder().catch(report)}>
            {t(locale, "settings.openFolder")}
          </button>
          <button type="button" onClick={() => api.openSettingsFile().catch(report)}>
            {t(locale, "settings.openFile")}
          </button>
        </div>
        <p className="help">{t(locale, "settings.commandsHelp")}</p>
      </div>
    </main>
  );
}

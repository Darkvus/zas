import { type FormEvent, useState } from "react";
import { api, type Status } from "./api";
import { type Locale, type Message, t, toMessage } from "./i18n";

interface Props {
  locale: Locale;
  problem: Message;
  onChange: (status: Status) => void;
}

/** Shown when the shortcut or the settings file needs attention. */
export function HotkeyNotice({ locale, problem, onChange }: Props) {
  const [shortcut, setShortcut] = useState("Alt+Shift+Space");
  const [error, setError] = useState<Message | null>(null);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    setError(null);
    api.setHotkey(shortcut).then(onChange, (reason: unknown) => setError(toMessage(reason)));
  };

  return (
    <section className="notice" role="alert">
      <p>{t(locale, problem.key, problem.params)}</p>
      <form onSubmit={submit}>
        <label htmlFor="shortcut">{t(locale, "hotkey.label")}</label>
        <input
          id="shortcut"
          value={shortcut}
          onChange={(event) => setShortcut(event.target.value)}
          spellCheck={false}
        />
        <button type="submit">{t(locale, "hotkey.use")}</button>
      </form>
      {error && <p>{t(locale, error.key, error.params)}</p>}
    </section>
  );
}

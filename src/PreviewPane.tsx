import { type Locale, t } from "./i18n";
import { formatModified, type PreviewData } from "./preview";

/** The pane beside the results: a look at the selected project, file or clipboard entry. */
export function PreviewPane({ locale, data }: { locale: Locale; data: PreviewData | null | undefined }) {
  return (
    <aside className="preview" aria-label={t(locale, "preview.label")} tabIndex={-1}>
      {data === undefined ? (
        <p className="preview-note">{t(locale, "preview.loading")}</p>
      ) : data === null ? (
        <p className="preview-note">{t(locale, "preview.none")}</p>
      ) : data.kind === "project" ? (
        <>
          <dl className="preview-facts">
            <dt>{t(locale, "preview.location")}</dt>
            <dd>{data.place}</dd>
            <dt>{t(locale, "preview.path")}</dt>
            <dd className="preview-path">{data.path}</dd>
            <dt>{t(locale, "preview.branch")}</dt>
            <dd>{data.branch ?? t(locale, "preview.noBranch")}</dd>
            <dt>{t(locale, "preview.state")}</dt>
            <dd className={data.dirty ? "preview-dirty" : "preview-clean"}>
              {t(locale, data.dirty ? "preview.dirty" : "preview.clean")}
            </dd>
          </dl>
          <h3>{t(locale, "preview.commits")}</h3>
          {data.commits.length > 0 ? (
            <ul className="preview-commits">
              {data.commits.map((commit, index) => (
                <li key={index}>{commit}</li>
              ))}
            </ul>
          ) : (
            <p className="preview-note">{t(locale, "preview.noCommits")}</p>
          )}
          {data.readme && (
            <>
              <h3>{t(locale, "preview.readme")}</h3>
              <pre className="preview-text">{data.readme}</pre>
            </>
          )}
        </>
      ) : data.kind === "file" ? (
        <>
          <dl className="preview-facts">
            <dt>{t(locale, "preview.path")}</dt>
            <dd className="preview-path">{data.path}</dd>
            {data.size && (
              <>
                <dt>{t(locale, "preview.size")}</dt>
                <dd>{data.size}</dd>
              </>
            )}
            {data.modified !== null && (
              <>
                <dt>{t(locale, "preview.modified")}</dt>
                <dd>{formatModified(data.modified, locale)}</dd>
              </>
            )}
          </dl>
          {data.content === "text" && data.text !== null ? (
            <pre className="preview-text">
              {data.text}
              {data.truncated ? "\n…" : ""}
            </pre>
          ) : (
            <p className="preview-note">
              {t(
                locale,
                data.content === "folder"
                  ? "preview.folder"
                  : data.content === "binary"
                    ? "preview.binary"
                    : "preview.unreadable",
              )}
            </p>
          )}
        </>
      ) : (
        <>
          <p className="preview-note">{t(locale, "preview.chars", { chars: String(data.chars) })}</p>
          <pre className="preview-text">{data.text}</pre>
        </>
      )}
    </aside>
  );
}

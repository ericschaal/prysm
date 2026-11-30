import type { AdapterSide, PreviewClient } from '@prysm/application-client';
import { LightsIcon, VideoIcon } from './path-icons';
import { drawPicture } from './preview-canvas';
import { usePreviewStream } from './preview-stream';
import type { Status } from './section-state';

export function SectionStatus({
  section,
  status,
  preview,
  hint,
  brief = false,
}: {
  section: AdapterSide;
  status: Status;
  preview?: PreviewClient;
  /** What to check while it fails, from the saved kind. */
  hint?: string;
  brief?: boolean;
}) {
  const { canvasRef, view } = usePreviewStream(
    preview,
    !!status.picture,
    drawPicture,
  );
  const showing = !!status.picture && view.kind === 'frame';
  const mark = section === 'capture' ? <VideoIcon /> : <LightsIcon />;
  const detail = showing ? `${view.source} · ${status.detail}` : status.detail;
  const more = brief
    ? []
    : [status.details, hint].filter((line) => line !== undefined);
  return (
    <div
      className="section-status"
      data-section={section}
      data-tone={status.tone}
      role="status"
      aria-label={section === 'capture' ? 'Video source now' : 'Lights now'}
    >
      <div className="section-status-main">
        <span className="section-status-tile" data-picture={showing}>
          {section === 'capture' ? (
            <canvas ref={canvasRef} aria-hidden="true" hidden={!showing} />
          ) : null}
          {showing ? null : mark}
        </span>
        <span className="section-status-text">
          <span className="section-status-title">{status.title}</span>
          {detail ? (
            <span className="section-status-detail">{detail}</span>
          ) : null}
        </span>
      </div>
      {more.length ? (
        <div className="section-status-more">
          {more.map((line) => (
            <p key={line}>{line}</p>
          ))}
        </div>
      ) : null}
    </div>
  );
}

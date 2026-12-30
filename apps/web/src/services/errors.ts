export type SessionViewerErrorCode = 'transport_unavailable' | 'http_error' | 'invalid_payload' | 'invalid_request' | 'aborted' | 'unknown';

export interface SessionViewerErrorDetails {
  status?: number;
  cause?: unknown;
  endpoint?: string;
}

export class SessionViewerError extends Error {
  readonly code: SessionViewerErrorCode;
  readonly details: SessionViewerErrorDetails;

  constructor(code: SessionViewerErrorCode, message: string, details: SessionViewerErrorDetails = {}) {
    super(message);
    this.name = 'SessionViewerError';
    this.code = code;
    this.details = details;
  }
}

export const isAbortError = (error: unknown): boolean => error instanceof DOMException && error.name === 'AbortError';

export class RequestSequencer {
  private currentSequence = 0;
  private activeController: AbortController | undefined;

  begin(externalSignal?: AbortSignal): { sequence: number; signal: AbortSignal } {
    this.activeController?.abort();
    const controller = new AbortController();
    this.activeController = controller;
    const sequence = ++this.currentSequence;
    if (externalSignal) {
      if (externalSignal.aborted) controller.abort();
      else externalSignal.addEventListener('abort', () => controller.abort(), { once: true });
    }
    return { sequence, signal: controller.signal };
  }

  isCurrent(sequence: number): boolean {
    return sequence === this.currentSequence && this.activeController?.signal.aborted !== true;
  }

  cancel(): void {
    this.currentSequence += 1;
    this.activeController?.abort();
    this.activeController = undefined;
  }

  async run<T>(task: (signal: AbortSignal, sequence: number) => Promise<T>): Promise<T | undefined> {
    const { sequence, signal } = this.begin();
    try {
      const result = await task(signal, sequence);
      return this.isCurrent(sequence) ? result : undefined;
    } catch (error) {
      if (isAbortError(error) || signal.aborted) return undefined;
      throw error;
    }
  }
}

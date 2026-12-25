import { invokeCmd } from '../../../transport';

/** DTO returned by the `oratio_transcribe` Tauri command (A4). */
export interface TranscribeResult {
  text: string;
  raw_text?: string;
  refined_text?: string | null;
}

/**
 * Capture `seconds` of microphone audio and transcribe it via the Oratio
 * plugin, returning the trimmed transcript text (empty string if nothing was
 * recognized). Throws on capture/transcription failure so callers surface it.
 */
export async function captureVoiceTranscript(seconds = 5, domainMode?: string | null): Promise<string> {
  const args = domainMode ? { seconds, domainMode } : { seconds };
  const result = await invokeCmd<TranscribeResult>('oratio_transcribe', args);
  return (result?.text ?? '').trim();
}

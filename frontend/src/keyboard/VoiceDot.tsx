import { HeadphoneOff, MicOff } from 'lucide-react';
import type { VoiceState } from './types';

const NAMES = ['', 'Microphone on, quiet', 'Talking', 'Microphone muted', 'Sound and microphone off'];

export function VoiceDot({ state, x, y, size }: { state: VoiceState; x: number; y: number; size: number }) {
  return (
    <div
      className="kb-voice"
      data-state={state}
      role="img"
      aria-label={NAMES[state] || undefined}
      aria-hidden={state === 0}
      style={{ left: x - size / 2, top: y - size / 2, width: size, height: size }}
    >
      <span className="kb-voice-disc" />
      <MicOff className="kb-voice-muted" size={size * 0.56} strokeWidth={2.4} aria-hidden />
      <HeadphoneOff className="kb-voice-deaf" size={size * 0.56} strokeWidth={2.4} aria-hidden />
    </div>
  );
}

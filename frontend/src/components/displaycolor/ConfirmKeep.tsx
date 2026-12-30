import { useEffect, useRef, useState } from 'react';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

export function ConfirmKeep({ seconds, onKeep, onBack, onExpired }: { seconds: number | null; onKeep: () => void; onBack: () => void; onExpired: () => void }) {
  const [left, setLeft] = useState(0);
  const back = useRef<HTMLButtonElement>(null);
  const expired = useRef(onExpired);
  expired.current = onExpired;
  useEffect(() => {
    if (seconds === null) return;
    const until = Date.now() + seconds * 1000;
    setLeft(seconds);
    const tick = window.setInterval(() => {
      const rest = Math.max(0, Math.ceil((until - Date.now()) / 1000));
      setLeft(rest);
      if (rest === 0) {
        window.clearInterval(tick);
        window.setTimeout(() => expired.current(), 250);
      }
    }, 250);
    return () => window.clearInterval(tick);
  }, [seconds]);
  return (
    <Dialog
      open={seconds !== null}
      onClose={onBack}
      title="Keep these colours?"
      description={<span aria-live="polite">They go back by themselves in {left} {left === 1 ? 'second' : 'seconds'}.</span>}
      initialFocusRef={back}
      width="sm"
      footer={
        <>
          <Button ref={back} variant="ghost" onClick={onBack}>Go back</Button>
          <Button variant="primary" onClick={onKeep}>Keep colours</Button>
        </>
      }
    />
  );
}

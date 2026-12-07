import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";

export function fakeMiniSqlEditor(handleKeys = false) {
  return function FakeMiniSqlEditor({
    value,
    onChange,
    onApply,
    onClear,
    ref,
  }: {
    value: string;
    onChange: (v: string) => void;
    onApply: (v: string) => void;
    onClear: () => void;
    ref?: Ref<{ apply: () => void; getNormalizedValue: () => string }>;
  }) {
    const [text, setText] = useState(value);
    const textRef = useRef(text);
    textRef.current = text;
    useEffect(() => { setText(value); }, [value]);
    useImperativeHandle(ref, () => ({
      apply: () => onApply(textRef.current),
      getNormalizedValue: () => textRef.current.trim(),
    }), [onApply]);
    return (
      <textarea
        aria-label="WHERE clause"
        value={text}
        onChange={(e) => { setText(e.target.value); onChange(e.target.value); }}
        onKeyDown={handleKeys ? (e) => {
          if (e.key === "Enter") { e.preventDefault(); onApply(textRef.current); }
          if (e.key === "Escape") { e.preventDefault(); onClear(); }
        } : undefined}
      />
    );
  };
}

import type { Saying } from "./useSaid";

export default function Said({ text, turn }: Saying) {
  return <p className="visually-hidden" role="status"><span key={turn}>{text}</span></p>;
}

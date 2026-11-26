import Pofu, { type Mood } from "../shared/Pofu";
import PofuWalker from "../shared/PofuWalker";

const MOODS: Mood[] = ["idle", "wave", "happy", "sympathetic", "sleepy", "cheer"];

/** Sadece geliştirmede (#pofu): maskotun bütün ruh hallerini yan yana gösterir. */
export default function PofuGallery() {
  return (
    <div className="grid min-h-screen grid-cols-3 place-items-center gap-6 p-10">
      {MOODS.map((m) => (
        <figure key={m} className="flex flex-col items-center gap-2">
          <Pofu mood={m} size={140} />
          <figcaption className="text-sm text-muted">{m}</figcaption>
        </figure>
      ))}
      <figure className="flex flex-col items-center gap-2">
        <Pofu mood="idle" size={140} walking />
        <figcaption className="text-sm text-muted">walking</figcaption>
      </figure>
      <div className="col-span-3 w-full">
        <PofuWalker size={70} />
      </div>
    </div>
  );
}

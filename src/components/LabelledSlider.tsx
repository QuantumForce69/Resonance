import { Slider, type SliderProps } from "./Slider";

/** A horizontal slider with its name on the left and its value on the right. `title` is the name shown, if it isn't `label`. */
export function LabelledSlider({ title, text, ...slider }: Omit<SliderProps, "orientation"> & { title?: string; text: string }) {
  return (
    <>
      <div className="mb-1.5 flex items-baseline justify-between">
        <span className="text-[13px] text-fog">{title ?? slider.label}</span>
        <span className="num text-[14px]">{text}</span>
      </div>
      <Slider {...slider} />
    </>
  );
}

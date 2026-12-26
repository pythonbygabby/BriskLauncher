/**
 * Original Brisk Launcher mark: two slanted fins (tangerine + pale) and a
 * turquoise pixel. Defined once in the `#mark` symbol inside `IconSprite`.
 */
export function BrandMark({
  size = 28,
  className,
}: {
  size?: number;
  className?: string;
}) {
  return (
    <svg width={size} height={size} viewBox="0 0 28 28" className={className} aria-hidden="true" focusable="false">
      <use href="#mark" />
    </svg>
  );
}

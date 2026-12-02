import brandMark from "../../../../../../assets/brand/lanpath.svg";
import { cn } from "@/lib/utils";

interface BrandMarkProps {
  className?: string;
}

export function BrandMark({ className }: BrandMarkProps) {
  return <img src={brandMark} className={cn("h-8 w-8 shrink-0", className)} alt="" />;
}

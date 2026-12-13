import React from "react";
import logoUrl from "@/assets/murmel-logo.png";

interface MurmelLogoProps {
  width?: number;
  className?: string;
}

/** Murmel-Logo (violetter Kreis, weißes Mikrofon) mit Namen, für die Seitenleiste. */
const MurmelLogo: React.FC<MurmelLogoProps> = ({ width = 120, className }) => (
  <div className={`flex items-center gap-2 ${className ?? ""}`} style={{ width }}>
    <img src={logoUrl} alt="" width={32} height={32} draggable={false} />
    {/* Markenname, wird nicht übersetzt */}
    {/* eslint-disable-next-line i18next/no-literal-string */}
    <span className="text-xl font-semibold tracking-tight">Murmel</span>
  </div>
);

export default MurmelLogo;

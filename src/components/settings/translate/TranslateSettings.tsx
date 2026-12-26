import React from "react";
import { useTranslation } from "react-i18next";
import { TranslationPanel } from "@/components/translate/TranslationPanel";

export const TranslateSettings: React.FC = () => {
  const { i18n } = useTranslation();
  return <TranslationPanel language={i18n.language} />;
};

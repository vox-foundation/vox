import React from 'react';
import {
  AXIS_LOCALES,
  changeLocale,
  useAxisLocale,
  type AxisLocale,
} from '../../lib/i18n/localeController';
import { VoxSelect } from '../ui/Select';

export interface LocaleSwitcherProps {
  className?: string;
}

export function LocaleSwitcher({ className }: LocaleSwitcherProps): React.ReactElement {
  const activeLocale = useAxisLocale();
  return (
    <div className={className ?? 'inline-flex items-center gap-2 text-xs'}>
      <span className="sr-only">Language</span>
      <VoxSelect
        data-testid="locale-switcher"
        aria-label="Language"
        size="xs"
        value={activeLocale}
        onValueChange={(next) => changeLocale(next as AxisLocale)}
        options={AXIS_LOCALES.map((entry) => ({
          value: entry.code,
          label: entry.nativeLabel,
        }))}
        className="text-xs"
      />
    </div>
  );
}

import React from 'react';
import { MarkdownVditorEditor } from './MarkdownVditorEditor.tsx';
import { useConfigStore } from '@/stores/config.ts';

interface Props {
  path: string;
  isDark?: boolean;
  headerExtra?: React.ReactNode;
}


export const MarkdownVditorPreview = ({ path, isDark, headerExtra }: Props) => {
  const { capabilities } = useConfigStore();
  const jsdelivrBase = capabilities?.jsdelivr_mirror_base;

  return (
    <MarkdownVditorEditor
      path={path}
      {...(typeof isDark === 'boolean' ? { isDark } : {})}
      {...(headerExtra ? { headerExtra } : {})}
      {...(jsdelivrBase ? { cdnBase: jsdelivrBase } : {})}
    />
  );
};

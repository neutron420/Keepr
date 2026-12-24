import * as React from 'react';
import { cn } from './utils';
import styles from './page-end-marks.module.css';

export type PageEndMarksProps = Omit<React.ComponentPropsWithoutRef<'span'>, 'children'>;

export function PageEndMarks({ className, ...props }: PageEndMarksProps) {
  return (
    <span
      aria-hidden="true"
      data-slot="page-end-marks"
      className={cn(styles.marks, className)}
      {...props}
    />
  );
}
PageEndMarks.displayName = 'PageEndMarks';

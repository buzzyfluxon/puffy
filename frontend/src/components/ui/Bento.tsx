import { motion } from 'motion/react';
import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { staggerChildren } from '../../lib/motion';

export function BentoGrid({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <motion.div variants={staggerChildren} initial="hidden" animate="show" className={cn('bento', className)}>
      {children}
    </motion.div>
  );
}

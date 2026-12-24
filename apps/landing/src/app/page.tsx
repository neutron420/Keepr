import { WorkflowStories } from '@/components/WorkflowStories';
import { Navbar } from '@/components/Navbar';
import { HeroStage } from '@/components/HeroStage';
import { SectionBreak, WireframeIntro } from '@/components/SectionBreak';
import { SecretsShowcase } from '@/components/SecretsShowcase';
import { RamVaultBand } from '@/components/RamVaultBand';
import { InterfacesShowcase } from '@/components/InterfacesShowcase';
import { StackGrid } from '@/components/StackGrid';
import { SecurityGuarantees } from '@/components/SecurityGuarantees';
import { QuickStartAndCta } from '@/components/QuickStartAndCta';
import { Footer } from '@/components/Footer';

export default function LandingPage() {
  return (
    <div className="flex min-h-screen flex-col">
      <Navbar />

      <main className="flex-1">
        <HeroStage />

        <SectionBreak id="products" label="PRODUCTS" tickColor="#56a600" showRightAccentStripe />
        <WireframeIntro />
        <SecretsShowcase />

        <RamVaultBand />

        <InterfacesShowcase />

        <SectionBreak id="workflows" label="INTEGRATIONS" showRightAccentStripe />
        <StackGrid />

        <div id="security" className="border-t border-[var(--v2-color-border)]" />
        <SecurityGuarantees />
        <WorkflowStories />

        <SectionBreak label="QUICK START" showRightAccentStripe />
        <QuickStartAndCta />
      </main>

      <Footer />
    </div>
  );
}

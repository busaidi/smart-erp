import { Assets, Currencies, type Asset, type Rate } from './Finance';
import { Projects, Manufacturing, type Project, type Order } from './Production';
import { Crm, Pos, type Opportunity, type Shift } from './Sales';

type Props =
    | { module: 'pos'; rows: Shift[] }
    | { module: 'crm'; rows: Opportunity[] }
    | { module: 'assets'; rows: Asset[]; today: string }
    | { module: 'currencies'; rows: Rate[]; today: string }
    | { module: 'projects'; rows: Project[] }
    | { module: 'manufacturing'; rows: Order[] };

export default function Index(props: Props) {
    switch (props.module) {
        case 'pos':
            return <Pos rows={props.rows} />;
        case 'crm':
            return <Crm rows={props.rows} />;
        case 'assets':
            return <Assets rows={props.rows} today={props.today} />;
        case 'currencies':
            return <Currencies rows={props.rows} today={props.today} />;
        case 'projects':
            return <Projects rows={props.rows} />;
        case 'manufacturing':
            return <Manufacturing rows={props.rows} />;
    }
}
